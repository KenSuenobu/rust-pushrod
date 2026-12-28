# 2. Releases gather tickets, and the owner picks the number

**Status:** accepted, 2026-12-23 · **Decided by:** Ken · **Amended:** 2026-12-25, by Ken: ordinary releases are patches, and a minor one is a milestone

## Problem

Every ticket was a release of its own, with a new patch number even for a feature: 85 versions in nine days. The documentation promised that a patch holds only fixes. And 1.0.82 changed what a custom check with no function does ([#977](https://github.com/KenSuenobu/rust-pushrod/issues/977)): right, but a program that relied on the old behavior stops working after a `cargo update` that looked harmless.

## Decision

**Tickets merge without a version. A release gathers them, about once a week, and is a patch. A minor release is a milestone that the owner calls: a stop between releases, much like v1, v2, and v3 of Chassis.**

- **Patch** for everything ordinary: fixes, features, changes, and deprecations.
- **Minor** when the owner says so (`./release.sh --level minor`). A release that removes something deprecated, or takes up a breaking version of an outside crate, is also at least a minor one (decisions [3](0003-outside-types-follow-their-own-versions.md) and [4](0004-deprecate-wait-six-months-remove.md)).
- **Major** when something of Pushrod's own breaks.
- **The owner's `--level` always wins.** The scripts and CI only warn when the changelog calls for more, and a release goes ahead with nothing in the changelog.
- **The changelog says what a correct program could notice.** The number doesn't, so the section of each entry has to be right.
- **After a release, the person whose program broke is right about what broke.** They report it, and the maintainer judges how serious it is and releases a fix.
- **A major release is for a change in fundamentals,** such as replacing events with callbacks. Theming and other additions are not. What counts is how much a user has to change, not how much of Pushrod did.
- A user who wants no surprises pins the version (`"=1.1.0"`). The documentation says how.

## Why

`cargo update` installs patch and minor releases without asking, and stops only at a major one. So a feature reaches the same people under either number, and what protects them is that nothing public breaks without a warning. That leaves the minor number free to mark a milestone.

## Options not chosen

- **The largest change decides the number, as semantic versioning says.** This was the decision until 2026-12-25. Nearly every release holds a feature, so nearly every one would be a minor, and the number would mark nothing.
- **One release for each ticket, numbered by the book.** Honest, but Pushrod would be at about 1.79 after nine days, and a number that moves ten times a day tells nobody anything.
- **No promise at all: ship, and let people pin.** Less work. But few people pin, and the ones who don't are the ones who complain.

## What it costs

- A finished ticket waits up to a week to reach crates.io. An urgent fix doesn't wait, but it takes along whatever else has merged.
- Somebody has to make the release. The owner runs `./release.sh` when he wants one.
- This departs from semantic versioning, which keeps features out of patches, so the documentation has to say it plainly. A user who wants only fixes can't tell from the number: they read the changelog, or pin.
- Choosing the section is a judgement. CI can check that an entry is there, but not that the section is right.

## How hard it is to undo

The rule: easy. A release: impossible. crates.io never deletes a version.

## What gets better besides

Tickets no longer all edit the same 25 files to move the number, which made parallel pull requests conflict.
