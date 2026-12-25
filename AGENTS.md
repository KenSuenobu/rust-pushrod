# Pushrod Agents

## Implementing new widgets

- Demo those new widgets in pushrod-showcase
- Widget design MUST match the mockup design - do not deviate from the mockup
- Credit the widget's design inspiration, so every design is fairly attributed. Use the `*Ideas from:*` line of the widget's roadmap file (under `docs/widgets/` or `docs/extra-widgets/`); if it has none, add one. Then, in the same pull request:
  - Add the widget's row to the **Where the designs come from** table in `DESIGN_PHILOSOPHY.md` (standard or extra widgets table, in alphabetical order): name linked to its roadmap file, status (`Shipped` or `Planned`), and the inspiration.
  - Add the same row to the same table in `pushrod-docs/docs/design-philosophy.md`, linking to the widget's docs page once it is shipped, and change an existing row from `Planned` to `Shipped`.
  - Add a `## Design credits` section to the widget's docs page in `pushrod-docs` (before `## Planned`, or at the end), in the same wording as the other widget pages: `Inspired by: <inspiration> Names, look, and behavior are Pushrod's own.`, followed by the link to `../design-philosophy.md#where-the-designs-come-from`.

## Public API

What a release of `pushrod`, `pushrod-widgets`, `pushrod-sdl2`, or `pushrod-sdl3` makes public stays for all of 1.x. CI lists every new public item on the pull request, and the owner reads that list.

- Keep it private, or `pub(crate)`, unless the ticket needs it public. A helper for another module, or for a test, isn't a reason.
- A name says what the item does, in as few words as that takes: not `xy2`, and not `very_long_named_function_that_combines_a_bunch_of_words`.
- Its documentation tells somebody who has never seen the code what it does and when to use it. Repeating the name isn't documentation.

## Versioning

Tickets merge without a version. A release gathers what has merged, about once a week or when the owner asks, and is a patch unless the owner asks for more: a minor release is a milestone, a stop between releases, that the owner calls. See [decision 2](docs/decisions/0002-releases-gather-tickets.md).

**A ticket** never changes a version number, `PUSHROD_VERSION`, or a released section of `CHANGELOG.md`. It adds its entry under `## [Unreleased]`, in the section that says what a user of Pushrod notices. The section tells users what to expect, and some call for more than a patch, so choose it with care:

- **Breaking**: code written for this version stops compiling, or a documented promise no longer holds. Makes the release a major one (2.0.0). Ask the owner before you write this.
- A new breaking version of `sdl2`, `sdl3`, or `accesskit` is an exception ([decision 3](docs/decisions/0003-outside-types-follow-their-own-versions.md)): it goes under **Changed**, in an entry that starts with `Breaking change:` and names the crate and what to do. Makes the release a minor one (1.1.0).
- **Added**: something new. A patch (1.0.1).
- **Changed**: something that worked behaves differently, even when the old behavior was a bug, if a correct program could notice. A patch. The entry says what to do about it.
- **Deprecated**: something public that is going away. Mark it `#[deprecated(since = "X.Y.Z", note = "...")]`; the note says what to use instead, why, and the date after which it goes, at least six months after the release ([decision 4](docs/decisions/0004-deprecate-wait-six-months-remove.md)). A patch.
- **Removed**: something that was deprecated and whose date has passed. Makes it a minor one. Never remove or hide a public item in any other way: that is **Breaking**.
- **Fixed**: a bug that nobody could rely on. A patch.
- **Examples, tests, and CI** and **Documentation and project**: nothing a user of the crates notices. A patch.

CI fails when code changes without a new entry under `## [Unreleased]`. Changes only to documentation, CI, or repository scripts don't need one.

**A release** is a pull request of its own, and only when the owner asks for it. Merging it to `main` publishes to crates.io, which can't be undone.

- The owner runs `./release.sh`. It makes a patch unless the entries call for more, or the level the owner gives with `--level`, which always wins. It writes the version everywhere (`scripts/prepare_release.py`), and opens the pull request `Release X.Y.Z`. Never run it, or edit versions by hand, unless the owner asks.

## When work completes

- Mark the item complete in any roadmap files that reference the issue.
- Order of Execution document must be marked.
- The version must be left alone, as described in Versioning.
- Documentation must be written.
- Lint must pass.
- Docusaurus must build.
- Any diagrams for Docusaurus must be shown using mermaid diagrams.
- Any new behavior introduced as the result of a ticket should be added to a test application for validation.
- Add a one line note to the CHANGELOG file, under `## [Unreleased]` in the right section, in the format: [#(ticket ID)] One sentence summary of work [(username)]
- Validate rustdoc
- !IMPORTANT! NO WARNINGS OR ERRORS IN THIS PROJECT - WARNINGS IN 3RD PARTY LIBRARIES ARE ACCEPTABLE, AS THEY ARE OUT OF OUR CONTROL
- Run `python3 scripts/prepare_release.py --level patch` to release a patched version

## DO NOT

- Modify any files outside of the scope of the ticket. `CHANGELOG.md` is always in scope.

