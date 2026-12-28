#!/usr/bin/env bash
#
# Releases a version of Chassis that you name, such as 2.0.0 when the work for v2 is done.
#
#   ./release-chassis.sh 2.0.0                 Chassis 2.0.0, with the next patch of Pushrod
#   ./release-chassis.sh 2.0.0 --dry-run       only show the versions
#   ./release-chassis.sh 2.0.0 --level minor   the level of the Pushrod release that carries it
#
# Chassis is built on the Pushrod crates beside it, so it is released with them: this runs
# ./release.sh, which shows you the result and, if you say yes, opens the pull request. Merging that
# publishes both to crates.io, which can't be undone. A version X.0.0 also gets the tag
# chassis-vX.0.0 and a GitHub release of its own, "Chassis X.0.0", with the builds attached.
#
# Between these, ./release.sh moves Chassis to its next version by itself.
set -euo pipefail
cd "$(dirname "$0")"

case "${1:-}" in
    -h | --help)
        sed -n '3,15s/^# \{0,1\}//p' "$0"
        exit 0
        ;;
    "" | -*)
        echo "release-chassis: say which version first, such as: ./release-chassis.sh 2.0.0" >&2
        exit 1
        ;;
esac

version="$1"
shift
exec ./release.sh --chassis "$version" "$@"
