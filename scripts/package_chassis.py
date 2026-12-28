#!/usr/bin/env python3
"""Packages a release build of Chassis with the SDL libraries it needs (issue #206).

The `chassis` executable links SDL2, SDL2_ttf, and SDL2_image, and those link image and font
libraries of their own. This script copies the executable and every library it needs, other than
the ones each operating system always has, into one folder, points the executable at the copies,
and archives the folder. The archive runs on a machine that has none of them installed.

* Linux: the libraries go in `lib/`. `patchelf` sets the executable's run path to `$ORIGIN/lib`
  and each library's to `$ORIGIN`. The C library, the display, audio, and GPU libraries come from
  the system (see `LINUX_SYSTEM`), and so does whatever only they need. Archive: `.tar.gz`.
* macOS: the libraries go in `lib/`. `install_name_tool` points every reference at
  `@executable_path/lib` or `@loader_path`, and everything is signed again (ad hoc), as Apple
  silicon requires. Libraries under `/usr/lib` and `/System` come from the system. Archive:
  `.tar.gz`.
* Windows: the `.dll` files of each `--lib-dir` go beside `chassis.exe`. Archive: `.zip`.

The folder and archive are named `chassis-<version>-<target>`, and hold README.md and LICENSE.
After packaging, the script runs the packaged `chassis --help`, which loads every library, and
fails if it does not start, or (Linux and macOS) if the executable or a packaged library needs one
that is neither in the folder nor the system's.

Usage:
    python3 scripts/package_chassis.py --binary target/release/chassis --version 1.0.83 \
        --target x86_64-linux --out dist [--lib-dir DIR ...]

Prints the archive's path. Exit status: 0 when the archive is written and its `chassis` starts,
1 otherwise.
"""

import argparse
import os
import platform
import re
import shutil
import subprocess
import sys
import tarfile
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# Libraries every Linux desktop has, by the start of their file name: the C runtime, the display
# servers, input, audio, the GPU stack, and D-Bus with systemd. They are not copied; the copies
# would clash with the system's own (the GPU driver must match the kernel, for example).
LINUX_SYSTEM = (
    "linux-vdso", "ld-linux", "libc.", "libm.", "libdl.", "libpthread.", "librt.", "libresolv.",
    "libutil.", "libgcc_s.", "libstdc++.", "libX", "libxcb", "libxkbcommon", "libwayland-",
    "libdecor-", "libGL", "libEGL", "libOpenGL", "libdrm.", "libgbm.", "libvulkan.", "libasound.",
    "libpulse", "libpipewire-", "libjack.", "libsndio.", "libdbus-", "libsystemd.", "libudev.",
    "libcap.", "libgcrypt.", "libgpg-error.", "liblz4.", "libglib-", "libgobject-", "libgio-",
    "libgmodule-", "libffi.", "libpcre2-", "libmount.", "libblkid.", "libselinux.", "libibus-",
)

# Where macOS's own libraries are; references to them are left alone.
MACOS_SYSTEM = ("/usr/lib/", "/System/")


def run(*command, **options):
    """Runs a command and returns its output.

    Args:
        *command: The program and its arguments.
        **options: Passed on to `subprocess.run`.

    Returns:
        The command's standard output.
    """
    return subprocess.run(command, check=True, capture_output=True, text=True, **options).stdout


def linux_dependencies(path):
    """Returns the libraries a Linux executable or library loads, as the loader finds them.

    Args:
        path: The executable or library.

    Returns:
        A dict mapping each library's name (such as `libSDL2-2.0.so.0`) to its path, or to None
        when the loader cannot find it.
    """
    found = {}
    for line in run("ldd", path).splitlines():
        match = re.match(r"\s*(\S+) => (not found|(\S+))", line)
        if match:
            found[match.group(1)] = match.group(3)
    return found


def is_linux_system(name):
    """Returns whether a Linux library is one the system always has.

    Args:
        name: The library's file name, such as `libX11.so.6`.

    Returns:
        True when it is left to the system (`LINUX_SYSTEM`).
    """
    return name.startswith(LINUX_SYSTEM)


def linux_needed(path):
    """Returns the libraries a Linux executable or library names itself.

    Args:
        path: The executable or library.

    Returns:
        The names, without the libraries that those need in turn.
    """
    return run("patchelf", "--print-needed", path).split()


def linux_to_bundle(executable, found, needed=linux_needed):
    """Returns the libraries to package: what the executable needs, other than through the system.

    A library that only a system library needs, such as `libsndfile` for PulseAudio's, is left
    out: the loader takes it from the system, where the library that needs it is.

    Args:
        executable: The executable.
        found: Where the loader finds each library (`linux_dependencies`).
        needed: Returns the libraries a file names; `linux_needed` by default.

    Returns:
        A dict mapping each library's name to its path.

    Raises:
        SystemExit: A library isn't installed.
    """
    bundled = {}
    pending = [executable]
    while pending:
        for name in needed(pending.pop()):
            if name in bundled or is_linux_system(name):
                continue
            if found.get(name) is None:
                raise SystemExit(f"{name} is not found: install it before packaging")
            bundled[name] = found[name]
            pending.append(found[name])
    return bundled


def bundle_linux(stage, executable):
    """Copies the libraries a Linux executable needs into `lib/` and sets the run paths.

    Args:
        stage: The folder being packaged.
        executable: The executable in it.
    """
    lib = os.path.join(stage, "lib")
    os.makedirs(lib, exist_ok=True)
    for name, path in linux_to_bundle(executable, linux_dependencies(executable)).items():
        shutil.copy2(os.path.realpath(path), os.path.join(lib, name))
    run("patchelf", "--set-rpath", "$ORIGIN/lib", executable)
    for name in os.listdir(lib):
        copy = os.path.join(lib, name)
        os.chmod(copy, 0o755)
        run("patchelf", "--set-rpath", "$ORIGIN", copy)


def check_linux(stage, executable):
    """Checks that every library the packaged Linux files need is in the folder or the system.

    Args:
        stage: The packaged folder.
        executable: The executable in it.

    Returns:
        A list of problem descriptions, empty when every library is accounted for.
    """
    lib = os.path.join(stage, "lib")
    bundled = sorted(os.listdir(lib))
    problems = [
        f"{name} is not found" for name, path in linux_dependencies(executable).items() if path is None
    ]
    for path in [executable] + [os.path.join(lib, name) for name in bundled]:
        for name in linux_needed(path):
            if not is_linux_system(name) and name not in bundled:
                problems.append(f"{os.path.basename(path)} needs {name}, which is not in lib/")
    return problems


def macos_references(path):
    """Returns the libraries a Mach-O file names, in the order `otool -L` lists them.

    Args:
        path: The executable or library.

    Returns:
        The install names, without the library's own ID.
    """
    lines = run("otool", "-L", path).splitlines()[1:]
    names = [line.strip().split(" (")[0] for line in lines if line.strip()]
    own = run("otool", "-D", path).splitlines()[1:]
    return [name for name in names if not own or name != own[0].strip()]


def resolve_macos(reference, referrer, search):
    """Finds the file an install name refers to.

    Args:
        reference: The install name, such as `/opt/homebrew/opt/sdl2/lib/libSDL2-2.0.0.dylib` or
            `@rpath/libSDL2-2.0.0.dylib`.
        referrer: The original path of the file that holds the reference.
        search: Folders to look in for an `@rpath` or `@loader_path` name.

    Returns:
        The real path of the library.
    """
    if not reference.startswith("@"):
        return os.path.realpath(reference)
    name = reference.split("/", 1)[1]
    if reference.startswith("@loader_path/"):
        candidate = os.path.join(os.path.dirname(referrer), name)
        if os.path.exists(candidate):
            return os.path.realpath(candidate)
    for folder in search:
        candidate = os.path.join(folder, os.path.basename(name))
        if os.path.exists(candidate):
            return os.path.realpath(candidate)
    raise SystemExit(f"cannot find {reference} (named by {referrer})")


def bundle_macos(stage, executable, search):
    """Copies the libraries a macOS executable needs into `lib/` and rewrites the references.

    Homebrew's `sdl2` is sdl2-compat: SDL2's interface on top of SDL3, which it opens at run time
    (`dlopen`), so `otool` does not list it. When the bundled `libSDL2` is sdl2-compat, SDL3 is
    bundled beside it as `libSDL3.dylib`, the first name sdl2-compat looks for
    (`@loader_path/libSDL3.dylib`).

    Args:
        stage: The folder being packaged.
        executable: The executable in it.
        search: Folders to look in for `@rpath` names (Homebrew's `lib`, and any `--lib-dir`).
    """
    lib = os.path.join(stage, "lib")
    os.makedirs(lib, exist_ok=True)
    # Each file to rewrite, with the path its references were resolved against.
    pending = [(executable, executable, "@executable_path/lib/")]
    done = set()

    def add(source, name):
        """Copies a library into `lib/` under a name, once, and queues its own references."""
        copy = os.path.join(lib, name)
        if not os.path.exists(copy):
            shutil.copy2(source, copy)
            os.chmod(copy, 0o755)
            run("install_name_tool", "-id", f"@loader_path/{name}", copy)
            pending.append((copy, source, "@loader_path/"))

    def drain():
        """Rewrites every queued file's references, copying what they name."""
        while pending:
            path, original, prefix = pending.pop()
            if path in done:
                continue
            done.add(path)
            for reference in macos_references(path):
                if reference.startswith(MACOS_SYSTEM):
                    continue
                source = resolve_macos(reference, original, search)
                name = os.path.basename(source)
                add(source, name)
                run("install_name_tool", "-change", reference, prefix + name, path)

    drain()
    for name in os.listdir(lib):
        if name.startswith("libSDL2-") and is_sdl2_compat(os.path.join(lib, name)):
            add(resolve_macos("@rpath/libSDL3.dylib", executable, search), "libSDL3.dylib")
    drain()
    for name in os.listdir(lib):
        run("codesign", "--force", "--sign", "-", os.path.join(lib, name))
    run("codesign", "--force", "--sign", "-", executable)


def is_sdl2_compat(path):
    """Returns whether an SDL2 library is sdl2-compat, which opens SDL3 at run time.

    Args:
        path: The SDL2 library.

    Returns:
        True when the library names itself sdl2-compat.
    """
    with open(path, "rb") as library:
        return b"sdl2-compat" in library.read()


def check_macos(stage, executable):
    """Checks that every library a packaged macOS executable names is in the folder or the system.

    Args:
        stage: The packaged folder.
        executable: The executable in it.

    Returns:
        A list of problem descriptions, empty when every reference is accounted for.
    """
    lib = os.path.join(stage, "lib")
    problems = []
    files = [executable] + [os.path.join(lib, name) for name in sorted(os.listdir(lib))]
    for path in files:
        for reference in macos_references(path):
            if reference.startswith(MACOS_SYSTEM):
                continue
            name = os.path.basename(reference)
            local = reference.startswith(("@executable_path/lib/", "@loader_path/"))
            if not local or not os.path.exists(os.path.join(lib, name)):
                problems.append(f"{os.path.basename(path)} names {reference}")
    return problems


def bundle_windows(stage, lib_dirs):
    """Copies the `.dll` files of each library folder beside the Windows executable.

    Args:
        stage: The folder being packaged.
        lib_dirs: Folders whose `.dll` files the executable loads (SDL2's, SDL2_ttf's, and
            SDL2_image's `lib/x64`).
    """
    for folder in lib_dirs:
        for name in sorted(os.listdir(folder)):
            if name.lower().endswith(".dll"):
                shutil.copy2(os.path.join(folder, name), os.path.join(stage, name))


def archive(stage, out, system):
    """Archives the packaged folder.

    Args:
        stage: The packaged folder, inside `out`.
        out: Where the archive is written.
        system: `Linux`, `Darwin`, or `Windows`.

    Returns:
        The archive's path: a `.zip` on Windows, a `.tar.gz` elsewhere.
    """
    base = os.path.basename(stage)
    if system == "Windows":
        path = os.path.join(out, f"{base}.zip")
        with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as zipped:
            for folder, _, names in os.walk(stage):
                for name in sorted(names):
                    full = os.path.join(folder, name)
                    zipped.write(full, os.path.relpath(full, out))
        return path
    path = os.path.join(out, f"{base}.tar.gz")
    with tarfile.open(path, "w:gz") as tarred:
        tarred.add(stage, arcname=base)
    return path


def package(binary, version, target, out, lib_dirs, system=None):
    """Builds the folder and the archive, and checks that the packaged `chassis` starts.

    Args:
        binary: The release build of `chassis` (`chassis.exe` on Windows).
        version: The release version, such as `1.0.83`.
        target: The platform part of the name, such as `x86_64-linux`.
        out: Where the folder and archive are written.
        lib_dirs: Extra folders of libraries (Windows: the `.dll` folders; macOS: where to look
            for `@rpath` names).
        system: The operating system (`platform.system()` when None).

    Returns:
        The archive's path.
    """
    system = system or platform.system()
    stage = os.path.join(out, f"chassis-{version}-{target}")
    if os.path.exists(stage):
        shutil.rmtree(stage)
    os.makedirs(stage)
    executable = os.path.join(stage, os.path.basename(binary))
    shutil.copy2(binary, executable)
    for name in ("README.md", "LICENSE"):
        shutil.copy2(os.path.join(ROOT, "chassis", name), os.path.join(stage, name))

    problems = []
    if system == "Linux":
        bundle_linux(stage, executable)
        problems = check_linux(stage, executable)
    elif system == "Darwin":
        brew = run("brew", "--prefix").strip() if shutil.which("brew") else "/opt/homebrew"
        bundle_macos(stage, executable, list(lib_dirs) + [os.path.join(brew, "lib")])
        problems = check_macos(stage, executable)
    elif system == "Windows":
        bundle_windows(stage, lib_dirs)
    else:
        raise SystemExit(f"cannot package for {system}")

    if problems:
        raise SystemExit("\n".join(problems))
    started = subprocess.run([executable, "--help"], capture_output=True, text=True)
    if started.returncode != 0:
        raise SystemExit(f"the packaged chassis did not start:\n{started.stderr}")
    return archive(stage, out, system)


def main():
    """Parses the command line, packages Chassis, and prints the archive's path.

    Returns:
        The exit status: 0 when packaged.
    """
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--binary", required=True, help="the release build of chassis")
    parser.add_argument("--version", required=True, help="the release version, such as 1.0.83")
    parser.add_argument("--target", required=True, help="the platform name, such as x86_64-linux")
    parser.add_argument("--out", default="dist", help="where to write the archive")
    parser.add_argument("--lib-dir", action="append", default=[], help="a folder of libraries")
    arguments = parser.parse_args()
    os.makedirs(arguments.out, exist_ok=True)
    print(
        package(
            arguments.binary, arguments.version, arguments.target, arguments.out,
            arguments.lib_dir,
        )
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
