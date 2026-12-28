---
sidebar_position: 4
title: Changelog, Cargo metadata, and crates.io release
description: How the changelog is written, how it decides the next version, which Cargo metadata the published crates carry, and how a release reaches crates.io.
---

# Changelog, Cargo metadata, and crates.io release

Pushrod is published to crates.io as four crates: `pushrod`, `pushrod-widgets`,
`pushrod-sdl2`, and `pushrod-sdl3`. They are released together and always have the same version, so an application
can't mix a core from one release with widgets from another. This page covers the changelog, the
Cargo metadata, the checks that run on every pull request, and how a release is published.

[Chassis](../chassis/overview.md) is published with them as `pushrod-chassis`, along with the
three crates it needs: `pushrod-icons`, `pushrod-extra-widgets`, and `chassis-code-editor`. Each
of these keeps a version of its own (see [Chassis and its crates](#chassis-and-its-crates)).

## The changelog

Release notes are in [`CHANGELOG.md`](https://github.com/KenSuenobu/rust-pushrod/blob/main/CHANGELOG.md)
at the repository root. It follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
versions follow [Semantic Versioning](https://semver.org/), except that a patch may hold features (see
[Stability and versioning](../stability-and-versioning.md#semantic-versioning)). It starts with the modernized core
(pull request #10). Releases before that, up to 0.5.0, are not recorded.

Every pull request adds one line under `## [Unreleased]`, at the end of the right section. It doesn't
change the version, and it leaves the sections of released versions alone:

```markdown
## [Unreleased]

### Added

- [#40] Slider widget: drag, click, keys, step, ticks, value text; EventCtx::origin [username]
```

The format is `- [#<issue>] <one-sentence summary> [<username>]`. Use `[0]` for a change with no
issue.

### Which section

The section says what someone who uses Pushrod notices, and the next release is a patch unless a
section calls for more. A minor release is otherwise a milestone, which the owner calls with `--level minor`:

| Section | Use it when | The release is at least |
|---|---|---|
| **Breaking** | Code written for this version stops compiling, or a documented promise no longer holds | Major (2.0.0) |
| **Added** | There is something new | Patch (1.0.1) |
| **Changed** | Something that worked behaves differently, and a correct program could notice, even if the old behavior was a bug. Say what to do about it | Patch |
| **Deprecated** | Something public is going away. The entry and the compiler's warning give the date, at least six months after the release | Patch |
| **Removed** | Something deprecated is gone, and its date has passed. Anything else that disappears is **Breaking** | Minor (1.1.0) |
| **Fixed** | A bug is gone that nobody could rely on | Patch |
| **Examples, tests, and CI**, **Documentation and project** | Users of the crates notice nothing | Patch |

A new breaking version of the `sdl2`, `sdl3`, or `accesskit` crate goes under **Changed**, not **Breaking**,
in an entry that starts with *Breaking change*, and calls for a minor release (see [Types that aren't Pushrod's](../stability-and-versioning.md#types-that-arent-pushrods)):

```markdown
### Changed

- [#1234] Breaking change: `pushrod_sdl2::sdl2` is now sdl2 0.39. Only programs that use SDL's own types are affected [username]
```

`cargo semver-checks` finds code that would stop compiling. It can't see a change of behavior: only
the person who writes the entry can.

## Cargo metadata

Each published crate's `Cargo.toml` carries the metadata crates.io and docs.rs show:

| Field | Value |
|---|---|
| `version` | The same for all four crates, such as `0.1.0` |
| `description` | One line saying what the crate contains |
| `license` | `Apache-2.0` (from the workspace) |
| `repository` | `https://github.com/KenSuenobu/rust-pushrod` (from the workspace) |
| `homepage` | `https://pushrod.nobudata.com`, this documentation site (from the workspace) |
| `documentation` | The crate's docs.rs page, such as `https://docs.rs/pushrod` |
| `readme` | The crate's `README.md`, shown on its crates.io page |

Every dependency between the crates names both a path and the shared version, for example
`pushrod = { path = "..", version = "0.1.0" }`. The path is used inside the workspace, and the
version is used once the crate is on crates.io.

`[package.metadata.docs.rs]` in `pushrod` and both backends turns on the `parley` feature, so the
API reference on docs.rs includes the optional Parley text engine. The `bundled` feature is left
off (for `pushrod-sdl3`, with `no-default-features`) because it compiles SDL with CMake.

Some tests and the example of `pushrod-sdl3` are built from files of `pushrod-sdl2`, so both backends
are tested against the same code and images. They need the repository: they don't build from the
published package alone.

### Chassis and its crates

| Crate | What it is | Version |
|---|---|---|
| `pushrod-icons` | The bundled icon set | Its own; moves when its files changed |
| `pushrod-extra-widgets` | The extra widgets | Its own; moves when its files changed |
| `chassis-code-editor` | Chassis's code editor | Its own; moves when its files changed |
| `pushrod-chassis` | Chassis: the library `chassis` and the program `chassis` | Its own; moves with every release, or to the version you name (see [Releasing a version of Chassis](#releasing-a-version-of-chassis)) |

While one of these is at 0.x, Cargo treats a new *minor* version as a breaking one. So a feature moves
its patch number (0.6.11 to 0.6.12), and its minor number waits for a breaking change. From 1.0.0 on,
it moves by the same level as the release.

The name `chassis` on crates.io belongs to another crate, so the package is `pushrod-chassis`.
Its `[lib]` and `[[bin]]` are still named `chassis`: `cargo install pushrod-chassis` installs
`chassis`, and code that uses the library writes `use chassis::...`. Inside the workspace, refer
to the package as `-p pushrod-chassis` (`cargo run -p pushrod-chassis`), and depend on it as
`pushrod-chassis = { path = "..." }`.

These crates carry the same metadata as the core crates, and ask for the core's version in every
dependency on it. `check_release.py` checks both. A dev-dependency on a crate that is never
published, such as Chassis's on `pushrod-showcase`, names a path only, so it is left out of the
published package.

`pushrod-doc-samples` has `publish = false`. It only compiles the documentation's code samples and
is never published.

## Checks on every pull request

The **Release readiness** job in [CI](ci.md) runs four checks:

| Check | What it catches |
|---|---|
| `python3 scripts/test_check_release.py`, `python3 scripts/test_prepare_release.py`, and `python3 scripts/test_release_scripts.py` | Mistakes in the release check, the script that prepares a release, the list of crates to publish, and the Chassis packaging |
| `python3 scripts/check_release.py` | Crates with different versions, a dependency between them that asks for an old version, missing or wrong metadata (for Chassis and its crates too), a `readme` file that doesn't exist, or no `## [Unreleased]` section in the changelog |
| `python3 scripts/check_release.py --base <commit>` | Code that changed with no new entry under `## [Unreleased]`. For a release: a version that doesn't follow the last one, or that lost an entry; a version smaller than its changelog section calls for is only a warning. Changes only to documentation (`*.md`, `docs/`, `pushrod-docs/`), CI (`.github/`), or `scripts/` need no entry, and Dependabot's pull requests are skipped |
| `cargo publish --workspace --dry-run` | Anything crates.io would reject. It packages each crate as it would be uploaded, then builds the package on its own, without the rest of the repository |

Run them locally from the repository root:

```bash
python3 scripts/check_release.py
python3 scripts/check_release.py --base origin/main
cargo publish --workspace --dry-run
```

## Publishing a release

Publishing to crates.io is permanent. A version can be *yanked* (hidden from new projects) but
never deleted or replaced, so a release goes through a pull request of its own. It gathers everything
that has merged since the last one: about once a week, and sooner for an urgent fix. Merging a new version
to `main` publishes it; no one tags or publishes anything by hand.

```mermaid
flowchart TD
  tickets[Tickets merge, each with an entry under Unreleased] --> prepare[release.sh makes a patch, or the level you give]
  prepare --> pr[Pull request: Release X.Y.Z]
  pr --> merge[Merge to main]
  merge --> new{Is the version already on crates.io?}
  new -- yes --> skip[Nothing to do]
  new -- no --> check[check_release.py --tag vX.Y.Z]
  check --> test[cargo test --workspace]
  test --> which[unpublished_crates.py: the crates with a new version]
  which --> dry[cargo publish -p ... --dry-run]
  dry --> publish[cargo publish -p ...]
  publish --> core[pushrod]
  core --> widgets[pushrod-widgets]
  widgets --> sdl2[pushrod-sdl2]
  sdl2 --> sdl3[pushrod-sdl3]
  sdl3 --> chassis[Chassis's crates, those with a new version]
  chassis --> tag[Tag the commit vX.Y.Z]
  tag --> release[GitHub release from the changelog section]
  release --> builds[Chassis builds for Linux, macOS, Windows]
  builds --> attach[Attached to the release]
  check -- fails --> stop[Nothing is published]
  test -- fails --> stop
  dry -- fails --> stop
```

1. **Run** `./release.sh` on an up-to-date `main`. It makes a patch, or
   more when the sections waiting under `## [Unreleased]` call for it, writes the version to the four crates and everything
   that names them, moves the version of Chassis and of the other crates that changed, and puts the
   entries under `## [X.Y.Z] - YYYY-MM-DD`. `./release.sh --dry-run` only prints the versions, and
   `--level minor` (or `patch`, or `major`) sets the level itself, with a warning when the entries
   call for a larger one. With nothing waiting under `## [Unreleased]`, it releases only when you
   give `--level`.
2. **Read** the notes it shows as someone who uses Pushrod would. Answer `y`, and it opens a pull
   request named `Release X.Y.Z`. Any other answer puts everything back.
3. **Merge** once CI passes.
4. The [Release workflow](https://github.com/KenSuenobu/rust-pushrod/blob/main/.github/workflows/release.yml)
   runs on every push to `main`. It asks crates.io whether `pushrod` at the crate version exists.
   If it does (any merge that leaves the version alone), the workflow stops. If not, it runs
   `check_release.py --tag vX.Y.Z`, which stops the release unless the changelog has an
   `## [X.Y.Z]` section, then the tests. `scripts/unpublished_crates.py` lists the crates whose
   version crates.io doesn't have yet (the four core crates, and those of Chassis's crates that
   were bumped), and only those go through the dry run and `cargo publish`. The workflow then tags
   the commit `vX.Y.Z`, makes a GitHub release with the changelog section as its notes, builds
   Chassis for each platform (see [Chassis builds](#chassis-builds)), and starts the documentation site workflow again, so the
   [web Showcase](../platforms/web.md#on-the-documentation-site) is rebuilt from that tag. It can also be started by hand (**Run workflow**), which
   retries a release that failed.
5. **Check** that each crate's page on crates.io shows the new version, and that docs.rs has
   finished building its API reference (usually within an hour).

`cargo publish` uploads the crates in dependency order: `pushrod`, then
`pushrod-widgets`, then `pushrod-sdl2` and `pushrod-sdl3`, then `pushrod-icons`,
`pushrod-extra-widgets`, `chassis-code-editor`, and `pushrod-chassis`. The backends come last because their tests
and examples use `pushrod-widgets`, and crates.io rejects a crate whose dependencies, including
dev-dependencies, aren't published yet.

The workflow authenticates with the repository secret `CARGO_REGISTRY_TOKEN`, a crates.io API token
with the *publish-new* and *publish-update* scopes. Only the Release workflow reads it. Pull
requests never do.

### Releasing a version of Chassis

An ordinary release only moves Chassis to its next version. When the work for a version of Chassis is
done, such as v2, name that version:

```bash
./release-chassis.sh 2.0.0 --dry-run
./release-chassis.sh 2.0.0
```

This is `./release.sh` with Chassis's version given (`--chassis 2.0.0`), so everything under
[Publishing a release](#publishing-a-release) applies. Chassis is built on the crates beside it, so it
goes out with a Pushrod release, a patch unless you add `--level`, and needs an entry waiting under
`## [Unreleased]` or a `--level`. The version has to be later than the one Chassis has. The changelog section starts
with *This release includes Chassis 2.0.0.*

```mermaid
flowchart LR
  run[release-chassis.sh 2.0.0] --> pr[Pull request: Release X.Y.Z]
  pr --> merge[Merge to main]
  merge --> publish[Pushrod X.Y.Z and Chassis 2.0.0 on crates.io]
  publish --> core[Tag vX.Y.Z and release Pushrod X.Y.Z]
  publish --> own[Tag chassis-v2.0.0 and release Chassis 2.0.0]
```

When Chassis's version is an `X.0.0`, the Release workflow also tags the commit `chassis-vX.0.0` and
makes a GitHub release named `Chassis X.0.0`, with the Chassis builds attached under that version. Any
other version of Chassis is published to crates.io with no GitHub release of its own.

### Chassis builds

The **Chassis build** jobs of the Release workflow build `chassis` in release mode on four
runners, and attach the archive to the release:

| Runner | Archive | The SDL libraries |
|---|---|---|
| `ubuntu-24.04` | `chassis-X.Y.Z-x86_64-linux.tar.gz` | From apt, copied into `lib/` |
| `macos-15` | `chassis-X.Y.Z-aarch64-macos.tar.gz` | From Homebrew, copied into `lib/` |
| `macos-15-intel` | `chassis-X.Y.Z-x86_64-macos.tar.gz` | SDL's own builds (`scripts/install_sdl2_macos.sh`), copied into `lib/`: Homebrew has none for Intel |
| `windows-latest` | `chassis-X.Y.Z-x86_64-windows.zip` | The official VC development builds, `.dll` files beside `chassis.exe` |

`scripts/package_chassis.py` does the packaging. It copies every library `chassis` loads into the
archive, other than the ones each operating system always has: the C runtime, the display, audio,
and GPU libraries on Linux, with whatever only they need, and `/usr/lib` and `/System` on macOS. It then points `chassis` at the
copies (`patchelf` on Linux, `install_name_tool` and an ad hoc signature on macOS). Homebrew's SDL2
is sdl2-compat, which opens SDL3 at run time, so on macOS SDL3 is packed too. Finally the script
runs the packaged `chassis --help` and fails the job if it doesn't start, or if a library it needs is
neither in the archive nor the system's. CI packages the Linux and Intel Mac builds on every pull request too. Try it on your own machine after a release build:

```bash
cargo build --release -p pushrod-chassis --bin chassis
python3 scripts/package_chassis.py --binary target/release/chassis --version 0.0.0 --target test --out dist
```

### Release plan

| Version | Contents |
|---|---|
| 0.1 | Dialog applications: the core, the standard widgets, layouts, and modal dialogs |
| 0.2 | Forms: form files, the widget registry, and resources |
| 1.0 | After the MVP has been used in real applications |

`pushrod-sdl3` is published from 1.0.46 on. Once its first release is on crates.io, add it to the
**Semver checks** job in `ci.yml`, which compares each crate with its latest release.

### If a release goes wrong

If the Release workflow fails before publishing, nothing was uploaded. Fix the problem in a pull
request; the next push to `main` retries, because the version is still not on crates.io.

If it fails part way, after `pushrod` is uploaded, the workflow no longer retries: crates.io
refuses a version that already exists, and the version check sees `pushrod` as published. Publish
the rest by hand, in order, from the merge commit, then push the tag:

```bash
cargo publish -p pushrod-widgets
cargo publish -p pushrod-sdl2
cargo publish -p pushrod-sdl3
git tag v0.1.0 && git push origin v0.1.0
```

Publish Chassis's crates the same way, in the order above, skipping any whose version is already
on crates.io (`python3 scripts/unpublished_crates.py` lists the rest). If only a Chassis build
failed, the crates and the release are already out: run the failed **Chassis build** job again
from the workflow run's page.
