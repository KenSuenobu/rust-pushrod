# Security policy

## Supported versions

The **latest 1.x release** of the Pushrod crates and Chassis receives security fixes. The crates are released together
with matching versions. For an older one, upgrade to the latest: nothing public breaks on the way without a warning
([Stability and versioning](https://pushrod.nobudata.com/stability-and-versioning)).

## Reporting a vulnerability

**Do not open a public issue for a vulnerability.** Report it privately with GitHub's private
vulnerability reporting:

1. Open the repository's **Security** tab.
2. Choose **Report a vulnerability**.
3. Describe the problem, the affected version, and the steps to reproduce it.

Use fictional sample data in your report, for example `jane.doe@example.com` and
`/home/user/notes.txt`.

## What we promise

- **A security problem goes first,** ahead of new features and ordinary bugs.
- **You get an answer from a person within 3 working days.**
- **You are told what was decided, and why:** accepted, not enough information, or not a security problem.
- **You are told when the fix is out,** and you are credited unless you ask not to be.

There is no promised date for a fix, because that depends on the problem. If it takes long, ask, and you will be told
where it stands. Please keep the details private until the fix is out.

**You can send the fix too, and it is welcome.** Say so in your report, and you get access to the private copy where it is
made. Don't open an ordinary pull request for it: that is public, so it shows everybody the problem before there is a
release.

## How fixes are released

1. The fix is developed in a private advisory fork, so the details stay private until it ships.
2. A patch release is published to crates.io, with all the crates at matching versions. It doesn't wait for the weekly
   release.
3. A GitHub security advisory is published, with a RustSec advisory request when the issue affects
   crates.io users, and the fix is listed in [`CHANGELOG.md`](CHANGELOG.md).
4. You are credited in the advisory unless you ask not to be.

## Dependencies

CI runs [`cargo-deny`](https://embarkstudios.github.io/cargo-deny/) on every pull request. It fails
on a dependency with a known RustSec advisory, on a license outside the allowed list, and on a
source other than crates.io. Dependabot opens weekly update pull requests. See
[`deny.toml`](deny.toml) and [CI](https://pushrod.nobudata.com/contributing/ci).
