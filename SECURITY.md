# Security policy

## Supported versions

Pushrod is pre-1.0. Only the **latest 0.x minor release** of `pushrod`, `pushrod-widgets`,
`pushrod-sdl2`, and `pushrod-sdl3` receives security fixes. The crates are released together with matching versions.

| Version | Supported |
|---|---|
| Latest 0.x minor (see [`CHANGELOG.md`](CHANGELOG.md)) | Yes |
| Older 0.x minors | No: upgrade to the latest minor |

## Reporting a vulnerability

**Do not open a public issue for a vulnerability.** Report it privately with GitHub's private
vulnerability reporting:

1. Open the repository's **Security** tab.
2. Choose **Report a vulnerability**.
3. Describe the problem, the affected version, and the steps to reproduce it.

Use fictional sample data in your report, for example `jane.doe@example.com` and
`/home/user/notes.txt`. If you cannot use GitHub, send the same details to the placeholder contact
`security@example.com` (replace it with the maintainers' real address when one is published on the
repository's profile).

## What to expect

| Step | Target |
|---|---|
| Acknowledgement of your report | within 3 working days |
| First assessment (accepted, needs more information, or declined) | within 7 days |
| Status updates while a fix is prepared | at least every 14 days |
| Fix for a confirmed vulnerability | as soon as practical; the target is 90 days |

## How fixes are released

1. The fix is developed in a private advisory fork, so the details stay private until it ships.
2. A patch release of the latest 0.x minor is published to crates.io, with all the crates at
   matching versions.
3. A GitHub security advisory is published, with a RustSec advisory request when the issue affects
   crates.io users, and the fix is listed in [`CHANGELOG.md`](CHANGELOG.md).
4. You are credited in the advisory unless you ask not to be.

## Dependencies

CI runs [`cargo-deny`](https://embarkstudios.github.io/cargo-deny/) on every pull request. It fails
on a dependency with a known RustSec advisory, on a license outside the allowed list, and on a
source other than crates.io. Dependabot opens weekly update pull requests. See
[`deny.toml`](deny.toml) and [CI](https://pushrod.nobudata.com/contributing/ci).
