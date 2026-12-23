# 4. Deprecate, wait six months, then remove

**Status:** accepted, 2026-12-23 · **Decided by:** Ken

## Problem

Pushrod may never release 2.0. If only a major release may remove something, then nothing public could ever be removed, and mistakes would stay forever. The first one is a day old: `missing_check_message` became public in 1.0.82, and only Pushrod itself calls it.

## Decision

**A public item can go in a minor release: deprecate it, with the date of its removal in the warning; wait at least six months; then remove it or make it private.**

- **Never assume that nobody uses it.** That Pushrod itself doesn't call something says nothing about anybody else's program.
- **The warning says three things:** what to use instead (or that there is nothing), why, and the date. The compiler shows it to everyone who uses the item.
- **The six months start on the day the deprecation is released,** not when it is merged.
- **The date stands.** Six months of warning is the courtesy, and a complaint doesn't move it. The maintainer can still change his mind when somebody shows a need he didn't know about.
- **Nothing is removed without this.** An item that disappears with no warning is a breaking change, and makes the release a major one.

## Why

Dead code isn't free: it is read, tested, documented, and worked around. Six months with a date is long enough for anyone who builds their program now and then to see the warning and act on it.

## Options not chosen

- **Deprecate, hide it from the documentation, and never remove it.** Nobody's build would ever break. But the code stays, and so does everything that has to be kept working around it.
- **Remove only in a major release,** as semantic versioning says. With no 2.0 in sight, that means never.

## What it costs

- This departs from semantic versioning, so the documentation has to say it plainly. A `cargo update` can break the build of a program whose author ignored the warning, or who hasn't built it for six months.
- Somebody has to remember the date. A check lists the deprecations whose date has passed ([#989](https://github.com/KenSuenobu/rust-pushrod/issues/989)).

## How hard it is to undo

Easy: a deprecation can be taken back at any time before the removal. Afterwards the item can return, but the broken builds can't be unbroken.

## What doesn't match yet

- `missing_check_message`, and the check that every deprecation has a date: [#989](https://github.com/KenSuenobu/rust-pushrod/issues/989).
- `cargo semver-checks` refuses every removal in a minor release. It has to learn this rule before the first one, in July 2027 at the earliest.
