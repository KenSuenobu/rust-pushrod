#!/usr/bin/env python3
"""Lists what a pull request adds to the public API of the published crates.

What a release makes public stays for all of 1.x, and one `pub` in a long diff is easy to miss.
This script compares the source of two commits and writes a short Markdown list for the reviewer:
every new public item with the first sentence of its documentation, names worth a second look
first. It judges nothing and never fails a pull request. The reviewer decides.

It reads the source (formatted by rustfmt) and doesn't compile it, so it takes a second. It finds
functions, methods, types, constants, modules, public fields, and the methods of public traits.
It doesn't see what a macro or a `pub use` makes public, or new enum variants, and it may list an
item that no program can reach, because its module is private.

Usage:
    python3 scripts/list_public_api.py --base REF                (prints the list)
    python3 scripts/list_public_api.py --base REF --output FILE  (writes it; an empty file when
                                                                  nothing is new)
"""

import argparse
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import check_release  # noqa: E402

# The first line of the comment, by which the workflow finds the one it wrote before.
MARKER = "<!-- public-api-list -->"
# The source folder of each crate that keeps the 1.x promise.
SOURCES = {
    "pushrod": "src",
    "pushrod_widgets": "pushrod-widgets/src",
    "pushrod_sdl2": "pushrod-sdl2/src",
    "pushrod_sdl3": "pushrod-sdl3/src",
}
# A name of more words than this is worth a second look, and so is one shorter than SHORT letters.
LONG_WORDS = 5
SHORT = 3
# Short names that say what they mean.
CLEAR = set("x y w h r g b a id up on ok at to of or is no dx dy ui".split())
# The most items one list shows.
LIMIT = 200

ITEM = re.compile(
    r"^(?P<indent> *)pub (?:const |async |unsafe |extern \"C\" )*"
    r"(?P<kind>fn|struct|enum|trait|type|const|static|mod|union) (?P<name>\w+)"
)
FIELD = re.compile(r"^    pub (?P<name>\w+):")
TRAIT_METHOD = re.compile(r"^    (?:async |unsafe )*fn (?P<name>\w+)")
OWNER = re.compile(r"^(?:unsafe )?impl(?:<.*?>)? (?P<name>\w+)(?:<.*>)?(?: where.*)?(?: \{|$)")
CONTAINER = re.compile(r"^pub (?:struct|trait|union) (?P<name>\w+)")
TESTS = re.compile(r"^(?:pub(?:\(crate\))? )?mod (?:tests?|\w+_tests?) \{")


def module_path(crate, path):
    """Returns the Rust path of a source file's module.

    Args:
        crate: The crate's name in Rust, such as `pushrod_widgets`.
        path: The file, relative to the crate's `src` folder, such as `form/validation.rs`.

    Returns:
        The path, such as `pushrod_widgets::form::validation`.
    """
    parts = path.removesuffix(".rs").split("/")
    if parts[-1] in ("lib", "mod"):
        parts.pop()
    return "::".join([crate, *parts])


def first_sentence(lines):
    """Returns the first sentence of a documentation comment.

    Args:
        lines: The comment's lines, without their `///`.

    Returns:
        The sentence, or an empty string when there is none.
    """
    paragraph = []
    for line in lines:
        if not line.strip():
            break
        paragraph.append(line.strip())
    # A rustdoc link shows as the code it names: its target means nothing outside rustdoc.
    text = re.sub(r"\[(`[^`]+`)\](?:\([^)]*\)|\[[^\]]*\])?", r"\1", " ".join(paragraph))
    match = re.match(r"(.+?[.!?])(?:\s|$)", text)
    return match.group(1) if match else text


def public_items(module, text):
    """Finds the public items of one source file.

    Args:
        module: The module's Rust path, from `module_path`.
        text: The file's contents, formatted by rustfmt.

    Returns:
        A dict from each item's Rust path to `(kind, first sentence of its documentation)`.
    """
    items = {}
    owner = None  # The type whose block we are in.
    trait = False  # Whether that block is a public trait, whose methods are all public.
    skipping = False  # Whether we are in a block of tests.
    documentation = []
    for line in text.splitlines():
        stripped = line.strip()
        if skipping:
            skipping = line != "}"
            continue
        if stripped.startswith("///"):
            documentation.append(stripped[3:])
            continue
        if stripped.startswith("#[") or (documentation and stripped.startswith("//")):
            continue
        if line == "}":
            owner, trait = None, False
        elif TESTS.match(line):
            skipping = True
        found = ITEM.match(line)
        if found:
            kind, name = found["kind"], found["name"]
            inside = owner if found["indent"] else None
        elif (field := FIELD.match(line)) and owner:
            kind, name, inside = "field", field["name"], owner
        elif trait and (method := TRAIT_METHOD.match(line)):
            kind, name, inside = "trait method", method["name"], owner
        else:
            kind = None
        if kind and not (found and len(found["indent"]) > 4):
            path = "::".join(part for part in (module, inside, name) if part)
            items[path] = (kind, first_sentence(documentation))
        documentation = []
        if container := CONTAINER.match(line):
            if stripped.endswith("{") or not stripped.endswith((";", "}")):
                owner, trait = container["name"], line.startswith("pub trait")
        elif block := OWNER.match(line):
            owner, trait = (None if " for " in line else block["name"]), False
    return items


def items_at(root, commit):
    """Finds the public items of every published crate at a commit.

    Args:
        root: The repository root.
        commit: The commit.

    Returns:
        A dict from each item's Rust path to its kind and documentation, as `public_items`.
    """
    items = {}
    modules = {}
    for crate, folder in SOURCES.items():
        listed = check_release.git(root, "ls-tree", "-r", "--name-only", commit, "--", folder)
        for path in listed.splitlines():
            if path.endswith(".rs"):
                text = check_release.git(root, "show", f"{commit}:{path}")
                module = module_path(crate, path[len(folder) + 1 :])
                items.update(public_items(module, text))
                inner = [line[3:] for line in text.splitlines() if line.startswith("//!")]
                modules[module] = first_sentence(inner)
    # A module is usually documented at the top of its own file.
    for path, (kind, sentence) in items.items():
        if kind == "mod" and not sentence:
            items[path] = (kind, modules.get(path, ""))
    return items


def second_look(name):
    """Says why a name is worth a second look.

    Args:
        name: The item's name, without its path.

    Returns:
        The reason, or None when nothing stands out.
    """
    words = [word for word in re.split(r"_|(?<=[a-z0-9])(?=[A-Z])", name) if word]
    if len(words) > LONG_WORDS:
        return f"{len(words)} words"
    letters = re.sub(r"[^A-Za-z]", "", name)
    if len(letters) < SHORT and name.lower() not in CLEAR:
        return "says little"
    return None


def report(before, after):
    """Writes the list for the reviewer.

    Args:
        before: The public items at the base, from `items_at`.
        after: The public items of the pull request.

    Returns:
        The list in Markdown, or an empty string when there is nothing new.
    """
    new = sorted(path for path in after if path not in before)
    if not new:
        return ""
    names = {path: second_look(path.rsplit("::", 1)[1]) for path in new}
    looks = [path for path in new if names[path] or not after[path][1]]
    count = f"{len(new)} item{'' if len(new) == 1 else 's'}"
    lines = [
        MARKER,
        f"### New public API: {count}",
        "",
        "Once released, these stay for all of 1.x. Until then, renaming one or making it private "
        "costs nothing. Is each one needed, does its name say what it does, and is its "
        "documentation good?",
        "",
    ]
    if looks:
        lines += ["**Look at these first**", ""]
        for path in looks[:LIMIT]:
            reasons = [names[path]] if names[path] else []
            reasons += [] if after[path][1] else ["no documentation"]
            lines.append(f"- `{path}`: {', '.join(reasons)}")
        lines.append("")
    lines += ["<details open><summary>All of them</summary>", "", "| Item | | What it says |", "|---|---|---|"]
    for path in new[:LIMIT]:
        kind, sentence = after[path]
        lines.append(f"| `{path}` | {kind} | {sentence.replace('|', chr(92) + '|') or '*nothing*'} |")
    if len(new) > LIMIT:
        lines.append(f"| … and {len(new) - LIMIT} more | | |")
    lines += ["", "</details>", ""]
    return "\n".join(lines)


def main():
    """Compares the commit that is checked out with the base and writes the list.

    Returns:
        The exit status: always 0.
    """
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--base", required=True, help="the commit to compare with")
    parser.add_argument("--head", default="HEAD", help="the commit to list (HEAD)")
    parser.add_argument("--output", help="the file to write instead of printing")
    args = parser.parse_args()
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    text = report(items_at(root, args.base), items_at(root, args.head))
    if args.output:
        with open(args.output, "w", encoding="utf-8") as file:
            file.write(text)
    else:
        print(text or "Nothing new in the public API.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
