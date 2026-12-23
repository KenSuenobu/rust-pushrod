# 2. Releases gather tickets, and the changelog picks the number

**Status:** accepted, 2026-12-23 · **Decided by:** Ken

## Problem

Every ticket was a release of its own, with a new patch number even for a feature: 85 versions in nine days. The documentation promised that a patch holds only fixes. And 1.0.82 changed what a custom check with no function does ([#977](https://github.com/KenSuenobu/rust-pushrod/issues/977)): right, but a program that relied on the old behavior stops working after a `cargo update` that looked harmless.

## Decision

**Tickets merge without a version. A release gathers them, about once a week, and the largest change in it decides the number, as semantic versioning says.**

- **Major** when something breaks, **minor** for a feature or a change that a correct program could notice, **patch** for fixes alone.
- **Before a release, the maintainer decides,** by asking whether a correct program could notice. The changelog section of each entry records the answer, and `scripts/prepare_release.py` reads the version from it.
- **After a release, the person whose program broke is right about what broke.** They report it, and the maintainer judges how serious it is and releases a fix.
- **A major release is for a change in fundamentals,** such as replacing events with callbacks. Theming and other additions are minor. What counts is how much a user has to change, not how much of Pushrod did.
- A user who wants no surprises pins the version (`"=1.1.0"`). The documentation says how.

## Why

`cargo update` installs patch and minor releases without asking, and stops only at a major one. So the number isn't a label: it decides whose program changes overnight.

## Options not chosen

- **One release for each ticket, numbered by the book.** Honest, but Pushrod would be at about 1.79 after nine days, and a number that moves ten times a day tells nobody anything.
- **No promise at all: ship, and let people pin.** Less work. But few people pin, and the ones who don't are the ones who complain.

## What it costs

- A finished ticket waits up to a week to reach crates.io. An urgent fix doesn't wait, but it takes along whatever else has merged.
- Somebody has to make the release. The owner runs `./release.sh` when he wants one.
- Choosing the section is a judgement. CI can check that an entry is there, and that the version is large enough for it, but not that the section is right.

## How hard it is to undo

The rule: easy. A release: impossible. crates.io never deletes a version.

## What gets better besides

Tickets no longer all edit the same 25 files to move the number, which made parallel pull requests conflict.
