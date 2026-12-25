---
sidebar_position: 1
title: CI
---

# CI

Every pull request, and every push to `main`, runs the workflow in
[`.github/workflows/ci.yml`](https://github.com/KenSuenobu/rust-pushrod/blob/main/.github/workflows/ci.yml).
A change cannot merge while any job fails. The badge at the top of the
[README](https://github.com/KenSuenobu/rust-pushrod/blob/main/README.md) shows the state of `main`.

## What runs

| Job | Where | What it checks |
|---|---|---|
| **Rust** | Ubuntu with Rust 1.100.0 (the minimum supported version) and latest stable; macOS and Windows with latest stable | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `python3 scripts/check_docs.py` (doc headers), and `cargo doc --workspace --no-deps` with `RUSTDOCFLAGS=-D warnings` |
| **Documentation site** | Ubuntu | `npm ci && npm run build` in `pushrod-docs/`; broken links fail the build |
| **Golden-image rendering tests** | Ubuntu with Xvfb | `PUSHROD_GOLDEN=1 xvfb-run -a cargo test -p pushrod-sdl2 --test visual --test contacts` (every widget, and the [reference application](../guides/reference-application.md)'s screens); the same on SDL3 with `-p pushrod-sdl3`; on failure the diff images are uploaded as the `golden-diff` artifact (see [Golden-image rendering tests](golden-image-rendering-tests.md)); then `cargo run -p pushrod-showcase -- --tour` and `cargo test -p pushrod-showcase --test tour` compare every [showcase](../guides/showcase.md) page with `pushrod-showcase/tests/golden/`, on SDL2 and on SDL3; then `cargo test -p chassis-code-editor --test golden` compares every [code editor](../chassis/code-editor.md#tests-and-golden-images) mockup state with `chassis-code-editor/tests/golden/`, and `cargo test -p pushrod-chassis --test golden` compares [Chassis's main screens](testing.md#chassis) with `chassis/tests/golden/`; then `xvfb-run -a cargo test -p pushrod-sdl2 --test soak`, and the same for `pushrod-sdl3`, runs the [soak test](memory-and-safety.md#the-soak-test) |
| **AddressSanitizer** | Ubuntu with nightly Rust and Xvfb | `RUSTFLAGS=-Zsanitizer=address cargo +nightly test -p pushrod-sdl2 -p pushrod-sdl3 --lib --tests --target x86_64-unknown-linux-gnu`: every SDL test and the soak test, stopping at a use-after-free or double free (see [Engineering: memory and safety](memory-and-safety.md)) |
| **Performance benchmarks** | Ubuntu | `python3 scripts/check_benchmarks.py`: a budget over its tolerance fails, a slow timing warns; the results are uploaded as the `benchmark-results` artifact (see [Performance benchmarks and budgets](performance-benchmarks-and-budgets.md)) |
| **cargo-deny** | Ubuntu | `cargo deny check advisories licenses bans sources` against [`deny.toml`](https://github.com/KenSuenobu/rust-pushrod/blob/main/deny.toml): a RustSec vulnerability or unmaintained crate, a license outside the allowed list, or a non-crates.io source fails; a yanked crate and a duplicate version warn (see [Supply chain](#supply-chain)) |
| **Conformance** | the **Rust** job | `cargo test --workspace` includes `tests/conformance/`, which checks every guarantee in the [specifications](specs.md) |
| **Semver checks** | Ubuntu | `cargo semver-checks` (through `obi1kenobi/cargo-semver-checks-action`) for `pushrod`, `pushrod-widgets`, and `pushrod-sdl2` against their latest release on crates.io (`pushrod-sdl3` joins them after its first release): a breaking change fails unless the version in `Cargo.toml` is a new major one. Everything else, a patch release too, is checked by the rules of a minor release, because a patch may hold features and deprecations (see [Stability and versioning](../stability-and-versioning.md)) |
| **Documentation checks** | Ubuntu | `python3 scripts/check_widget_pages.py`, and `python3 scripts/check_deprecations.py` ([the deprecation check](#the-deprecation-check)) |
| **Flatpak of a Chassis project** | Ubuntu, then Fedora in a container | A sample project packaged with `chassis package flatpak`; `appstreamcli validate` and `desktop-file-validate`; then `scripts/check_flatpak.sh` installs the bundle and opens a file in the home folder with it (see [Packaging for Linux](../chassis/packaging-for-linux.md)) |
| **Sample data** | Ubuntu | `python3 scripts/check_sample_data.py` |
| **Release readiness** | Ubuntu | `python3 scripts/test_check_release.py`, `python3 scripts/test_prepare_release.py`, `python3 scripts/check_release.py` (matching versions, crates.io metadata, an `Unreleased` changelog section), on pull requests `check_release.py --base` (a change to code has a changelog entry, and a release has the right version), and `cargo publish --workspace --dry-run` (see [Changelog, Cargo metadata, and crates.io release](changelog-cargo-metadata-and-crates-io-release.md)) |

[`.github/workflows/public-api.yml`](https://github.com/KenSuenobu/rust-pushrod/blob/main/.github/workflows/public-api.yml)
writes a comment on a pull request that adds to the public API: every new item of the four core crates with the first
sentence of its documentation, and names worth a second look first. It never fails. Try it on your
branch with `python3 scripts/list_public_api.py --base origin/main`.

[`.github/workflows/docs.yml`](https://github.com/KenSuenobu/rust-pushrod/blob/main/.github/workflows/docs.yml)
also runs on pull requests and pushes to `main`. It builds the documentation site, the API
reference, and the [web Showcase](../platforms/web.md#on-the-documentation-site) from the newest
release tag, and publishes them from `main`.

Another workflow, [`.github/workflows/fuzz.yml`](https://github.com/KenSuenobu/rust-pushrod/blob/main/.github/workflows/fuzz.yml),
runs every night and on demand, not on pull requests:

| Job | Where | What it checks |
|---|---|---|
| **Fuzz** | Ubuntu with nightly Rust, one job per target | `cargo fuzz run TARGET -- -max_total_time=600` for `form_load`, `form_roundtrip`, `resource_set`, `mask_and_validate`, `import_outline`, `import_vb`, `import_delphi`, and `import_gem`, from a corpus seeded with the test fixtures; crashing inputs are uploaded as the `fuzz-artifacts-TARGET` artifact (see [Fuzzing and property tests](fuzzing.md)) |

Warnings fail the build: Clippy and rustdoc run with `-D warnings`, so fix every warning rather than silencing it.
SDL2, SDL2_ttf, and SDL2_image are installed with `apt` on Linux, Homebrew on macOS, and the
SDL development zips on Windows. SDL3 needs no such step: `pushrod-sdl3` builds it from source with
CMake, which every runner has. On Linux that build also needs the X11 and Wayland headers, which come
with `libsdl2-dev`, `libxss-dev` and `libxtst-dev`.

## Run the checks locally

From the repository root:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 scripts/check_docs.py
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
python3 scripts/check_sample_data.py
python3 scripts/check_benchmarks.py
python3 scripts/check_release.py
cargo publish --workspace --dry-run
cargo deny check advisories licenses bans sources
cargo semver-checks --package pushrod --package pushrod-widgets --package pushrod-sdl2
```

## Supply chain

The project's [security policy](https://github.com/KenSuenobu/rust-pushrod/blob/main/SECURITY.md)
says which versions get fixes and how to report a vulnerability privately. Two files guard the
dependencies:

- `deny.toml` configures `cargo-deny`. It fails on a known RustSec vulnerability, on any license
  outside Apache-2.0, MIT, BSD-2-Clause, BSD-3-Clause, Zlib, ISC, Unicode, and OFL-1.1, and on any
  source other than crates.io, and on an unmaintained crate (direct or transitive). Yanked crates
  and duplicate versions warn. Every exception added to the file needs a comment giving the reason.
- `.github/dependabot.yml` opens weekly update pull requests for Cargo, GitHub Actions, and the
  npm packages in `pushrod-docs/`, with minor and patch updates grouped into one pull request.

```mermaid
flowchart LR
    A[Pull request] --> B[cargo-deny job]
    B -->|advisory, license, or source violation| C[Merge blocked]
    B -->|clean| D[Merge allowed]
    E[Dependabot, weekly] --> A
```

Maintainer steps outside the repository: turn on **private vulnerability reporting** (Settings,
Code security) and add **cargo-deny** to the required status checks for `main`.

## The deprecation check

`scripts/check_deprecations.py` reads every `#[deprecated]` in the published crates (`pushrod`, `pushrod-widgets`, `pushrod-sdl2`, `pushrod-sdl3`) and fails, printing the file and line, when one has:

- no `since = "X.Y.Z"`,
- no `note`, or a note that gives no reason or replacement, or
- no removal date in the note, written `YYYY-MM-DD`.

With `--base REF`, a deprecation that `REF` doesn't have is new, and its date must be at least six months from today. On pull requests CI runs it this way, with the PR's base commit. It also lists the deprecations whose date has passed: only those may be removed. This is [decision 4](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/decisions/0004-deprecate-wait-six-months-remove.md). The semver job still refuses every removal; it has to learn the rule before the first removal, in July 2027 at the earliest.

Run it, and its tests, locally:

```bash
python3 scripts/test_check_deprecations.py
python3 scripts/check_deprecations.py
```

## The sample-data check

Examples, tests, mockups, and documentation use fictional data only (see
[CONTRIBUTING.md](https://github.com/KenSuenobu/rust-pushrod/blob/main/CONTRIBUTING.md#sample-data-and-privacy)).
`scripts/check_sample_data.py` scans every tracked text file and fails, printing the file and line, when it finds:

- an e-mail address outside the reserved `example.com`, `example.org`, and `example.net` domains, or
- a home-directory path (`/home/...`, `/Users/...`, `C:\Users\...`) whose user name is not the placeholder `user`.

Use `jane.doe@example.com` and `/home/user/notes.txt` instead.

Crate manifests (every `Cargo.toml`) are not checked: their `authors` and contact links are real on purpose.
The licenses of third-party samples (every `LICENSES.md`) aren't either: a copyright notice has to stay as its author wrote it.

## Keeping the minimum Rust version current

**Policy:** Pushrod's minimum supported Rust version stays near the latest stable release: the
current stable release, or the one before it. Pushrod is young and uses new language and library
features as they arrive, so it doesn't promise to build on older compilers. Raising
`rust-version` is not treated as a breaking change, but it is listed under `Changed` in
`CHANGELOG.md` so users can see it. Raising it is allowed in a minor release (see
[Stability and versioning](../stability-and-versioning.md)).

`rust-version` in the workspace `Cargo.toml` is the minimum supported Rust version, and CI tests it on
Linux. When a new stable Rust is released, raise `rust-version` and the `1.100.0` entry in the
workflow matrix together, in one pull request, so they never disagree.
