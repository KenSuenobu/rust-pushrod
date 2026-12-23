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

Every ticket, and every other change to code, bumps the version in the same pull request. Merging the bump to `main` publishes the release (`.github/workflows/release.yml`), so never leave it for "release time". This applies to new widgets, features, and fixes alike, including changes only to unpublished crates such as `pushrod-extra-widgets`. Changes only to documentation, CI, or repository scripts do not need a bump. CI checks this on every pull request.

- Bump the **patch** number (for example 1.0.1 -> 1.0.2), even for new features.
- Set the same new version on `pushrod`, `pushrod-widgets`, `pushrod-sdl2`, and `pushrod-sdl3`, and on every dependency that names them.
- Update `PUSHROD_VERSION` in `chassis/src/project/io.rs`.
- Bump the patch number of `chassis`, `pushrod-doc-samples`, and `pushrod-docs` (`package.json` and `package-lock.json`).
- If the code of another crate changed (such as `pushrod-extra-widgets`), also bump its own patch number and every dependency that names it.
- In `CHANGELOG.md`, put the entry under a new `## [X.Y.Z] - YYYY-MM-DD` heading for the new version, along with anything still waiting under `## [Unreleased]`. Keep an empty `## [Unreleased]` heading above it. Pull request CI fails without the `Unreleased` heading, and the release fails without the version heading.
- Run `python3 scripts/check_release.py --tag vX.Y.Z` and `cargo test --workspace`; both must pass.

## When work completes

- Mark the item complete in any roadmap files that reference the issue.
- Order of Execution document must be marked.
- The version must be bumped as described in Versioning.
- Documentation must be written.
- Lint must pass.
- Docusaurus must build.
- Any diagrams for Docusaurus must be shown using mermaid diagrams.
- Any new behavior introduced as the result of a ticket should be added to a test application for validation.
- Add a one line note to the CHANGELOG file indicating the fix in the format: [#(ticket ID)] One sentence summary of work [(username)]
- Validate rustdoc
- !IMPORTANT! NO WARNINGS OR ERRORS IN THIS PROJECT - WARNINGS IN 3RD PARTY LIBRARIES ARE ACCEPTABLE, AS THEY ARE OUT OF OUR CONTROL

## DO NOT

- Modify any files outside of the scope of the ticket. The files listed in Versioning are always in scope.

