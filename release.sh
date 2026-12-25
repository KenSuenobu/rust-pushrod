#!/usr/bin/env bash
#
# Releases Pushrod, when you decide it's time.
#
#   ./release.sh                 a patch, unless something was removed or breaks
#   ./release.sh --dry-run       only show which version that would be
#   ./release.sh --level minor   the level you say, such as a minor for a milestone
#
# It takes what is waiting under "## [Unreleased]" in CHANGELOG.md, picks the version, writes it
# to every file that carries it, shows you the result, and, if you say yes, opens the pull request.
# Nothing is published until you merge that pull request. Publishing to crates.io can't be undone.
#
# The work is in scripts/prepare_release.py. The rules are in AGENTS.md, under Versioning.
set -euo pipefail
cd "$(dirname "$0")"

stop() {
    echo "release: $*" >&2
    exit 1
}

for argument in "$@"; do
    case "$argument" in
        -h | --help)
            sed -n '3,14s/^# \{0,1\}//p' "$0"
            exit 0
            ;;
        --dry-run)
            git fetch --quiet --tags origin
            exec python3 scripts/prepare_release.py "$@"
            ;;
    esac
done

[ "$(git branch --show-current)" = "main" ] || stop "switch to main first: git switch main"
[ -z "$(git status --porcelain --untracked-files=no)" ] || stop "commit or stash your changes first"
git fetch --quiet --tags origin
[ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] || stop "main isn't the same as on GitHub: git pull"

# From here on, anything but a finished pull request puts main back as it was.
undo() {
    git switch --quiet --force main
    [ -z "${branch:-}" ] || git branch --quiet -D "$branch" 2>/dev/null || true
    git restore .
    echo "release: nothing was released, and main is as it was"
}
trap undo EXIT

python3 scripts/prepare_release.py "$@"
version=$(python3 -c 'import sys; sys.path.insert(0, "scripts"); sys.dont_write_bytecode = True; import check_release; print(check_release.manifest_version(open("Cargo.toml", encoding="utf-8").read()))')
python3 scripts/check_release.py --tag "v$version"

notes=$(awk -v heading="## [$version]" 'index($0, heading) == 1 { found = 1; next } /^## \[/ { if (found) exit } found' CHANGELOG.md)
printf '\n===== Pushrod %s =====\n%s\n\n' "$version" "$notes"
read -r -p "Open the pull request for $version? [y/N] " answer || answer=""
case "$answer" in
    y | Y | yes | Yes) ;;
    *) exit 0 ;;
esac

name="release-$version"
if [ -n "$(git branch --all --list "$name" "origin/$name")" ]; then
    stop "the branch $name exists already: merge its pull request, or delete the branch"
fi
git switch --quiet --create "$name"
branch="$name"
git commit --quiet --all --message "Release $version"
git push --quiet --set-upstream origin "$branch"
trap - EXIT
git switch --quiet main

if command -v gh >/dev/null; then
    gh pr create --base main --head "$branch" --title "Release $version" --body "$notes"
else
    echo "Open it here: https://github.com/KenSuenobu/rust-pushrod/compare/main...$branch?expand=1"
fi
echo "When its checks pass, merge it. Merging publishes Pushrod $version to crates.io."
