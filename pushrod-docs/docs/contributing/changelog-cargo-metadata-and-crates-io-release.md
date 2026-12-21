---
sidebar_position: 4
title: Changelog, Cargo metadata, and crates.io release
description: How the changelog is written, which Cargo metadata the published crates carry, and how bumping the version publishes them to crates.io.
---

# Changelog, Cargo metadata, and crates.io release

Pushrod is published to crates.io as four crates: `pushrod`, `pushrod-widgets`,
`pushrod-sdl2`, and `pushrod-sdl3`. They are released together and always have the same version, so an application
can't mix a core from one release with widgets from another. This page covers the changelog, the
Cargo metadata, the checks that run on every pull request, and how a release is published.

## The changelog

Release notes are in [`CHANGELOG.md`](https://github.com/KenSuenobu/rust-pushrod/blob/main/CHANGELOG.md)
at the repository root. It follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
versions follow [Semantic Versioning](https://semver.org/). It starts with the modernized core
(pull request #10). Releases before that, up to 0.5.0, are not recorded.

Every pull request adds one line at the end of the right section. A pull request that changes code
puts it under the heading for the version it releases (see [Publishing a release](#publishing-a-release));
any other puts it under `## [Unreleased]`:

```markdown
## [Unreleased]

### Added

- [#40] Slider widget: drag, click, keys, step, ticks, value text; EventCtx::origin [username]
```

The format is `- [#<issue>] <one-sentence summary> [<username>]`. Use `[0]` for a change with no
issue. The sections are **Added**, **Changed**, **Fixed**, **Examples, tests, and CI**, and
**Documentation and project**.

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

`pushrod-doc-samples` has `publish = false`. It only compiles the documentation's code samples and
is never published.

## Checks on every pull request

The **Release readiness** job in [CI](ci.md) runs four checks:

| Check | What it catches |
|---|---|
| `python3 scripts/test_check_release.py` | Mistakes in the release check itself |
| `python3 scripts/check_release.py` | Crates with different versions, a dependency between them that asks for an old version, missing or wrong metadata, a `readme` file that doesn't exist, or no `## [Unreleased]` section in the changelog |
| `python3 scripts/check_release.py --base <commit>` | Code that changed without a higher version, or a new version with no `## [X.Y.Z]` section. Changes only to documentation (`*.md`, `docs/`, `pushrod-docs/`), CI (`.github/`), or `scripts/` need no bump, and Dependabot's pull requests are skipped |
| `cargo publish --workspace --dry-run` | Anything crates.io would reject. It packages each crate as it would be uploaded, then builds the package on its own, without the rest of the repository |

Run them locally from the repository root:

```bash
python3 scripts/check_release.py
python3 scripts/check_release.py --base origin/main
cargo publish --workspace --dry-run
```

## Publishing a release

Publishing to crates.io is permanent. A version can be *yanked* (hidden from new projects) but
never deleted or replaced, so a release goes through a pull request first. Every pull request that changes code is a release:
it bumps the patch version. Merging a version bump
to `main` publishes it; no one tags or runs anything by hand.

```mermaid
flowchart TD
  pr[Pull request: bump the version, add its changelog heading] --> merge[Merge to main]
  merge --> new{Is the version already on crates.io?}
  new -- yes --> skip[Nothing to do]
  new -- no --> check[check_release.py --tag vX.Y.Z]
  check --> test[cargo test --workspace]
  test --> dry[cargo publish --workspace --dry-run]
  dry --> publish[cargo publish --workspace]
  publish --> core[pushrod]
  core --> widgets[pushrod-widgets]
  widgets --> sdl2[pushrod-sdl2]
  sdl2 --> sdl3[pushrod-sdl3]
  sdl3 --> tag[Tag the commit vX.Y.Z]
  check -- fails --> stop[Nothing is published]
  test -- fails --> stop
  dry -- fails --> stop
```

1. **Open a pull request** that sets `version` in all four crates, and in every dependency
   between them, to the new version.
2. **In the same pull request, add** a `## [X.Y.Z] - YYYY-MM-DD` heading to `CHANGELOG.md`, below
   an empty `## [Unreleased]`, with the new entries and any still waiting under `Unreleased`.
3. **Merge** once CI passes.
4. The [Release workflow](https://github.com/KenSuenobu/rust-pushrod/blob/main/.github/workflows/release.yml)
   runs on every push to `main`. It asks crates.io whether `pushrod` at the crate version exists.
   If it does (any merge that leaves the version alone), the workflow stops. If not, it runs
   `check_release.py --tag vX.Y.Z`, which stops the release unless the changelog has an
   `## [X.Y.Z]` section, then the tests and the dry run, then `cargo publish --workspace`, and
   finally tags the commit `vX.Y.Z` and starts the documentation site workflow again, so the
   [web Showcase](../platforms/web.md#on-the-documentation-site) is rebuilt from that tag. It can also be started by hand (**Run workflow**), which
   retries a release that failed.
5. **Check** that each crate's page on crates.io shows the new version, and that docs.rs has
   finished building its API reference (usually within an hour).

`cargo publish --workspace` uploads the crates in dependency order: `pushrod`, then
`pushrod-widgets`, then `pushrod-sdl2` and `pushrod-sdl3`. The backends come last because their tests
and examples use `pushrod-widgets`, and crates.io rejects a crate whose dependencies, including
dev-dependencies, aren't published yet.

The workflow authenticates with the repository secret `CARGO_REGISTRY_TOKEN`, a crates.io API token
with the *publish-new* and *publish-update* scopes. Only the Release workflow reads it. Pull
requests never do.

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
