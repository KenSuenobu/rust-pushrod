# 3. Outside types follow their own versions

**Status:** accepted, 2026-12-23 · **Decided by:** Ken

## Problem

Pushrod may stay at 1.x for good: a new SDL would arrive as a crate of its own, and not make a 2.0. But some public functions take or return types of other crates, and those crates break on their own schedule. `sdl2` had 40 breaking versions so far, `accesskit` 25, `sdl3` 20. Each one that Pushrod takes up breaks programs that use those types, which would mean a 2.0 for somebody else's change.

## Decision

**Pushrod stays current. The types of `sdl2`, `sdl3`, and `accesskit` are the one exception to its version promise: they may change in a minor release, and the changelog says "Breaking change" when they do.**

- The entry goes under **Changed**, starts with *Breaking change*, and names the crate, its new version, and who is affected.
- Everything that is Pushrod's own keeps the promise in full. So does `regex`, which is at 1.x.
- The exception is for these three crates. Another outside type in the public API needs a decision first.

## Options not chosen

- **Hide them behind types of Pushrod's own.** The cleanest for users. But it is a lot to build and keep up, and a program that wants to draw with SDL directly couldn't.
- **Stay on today's versions.** Free, until one of them has a security fix that Pushrod can't take.

## What it costs

- Now and then `cargo update` breaks the build of a program that uses SDL's types itself. Its author gets a compiler error, not a silent change, and an entry that explains it.

## How hard it is to undo

Easy to tighten: hiding the types later would be one more change under this same exception. Hard to widen: taking back a promise people rely on is what this decision avoids.
