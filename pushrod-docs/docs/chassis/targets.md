---
title: Targets
description: "The platforms Chassis offers, per backend: Pushrod draws through SDL, so the list is what SDL2 and SDL3 build for, each with a support level, a minimum OS, and how it is built and run."
---

# Targets

Offering every target Rust knows would invite targets where Pushrod can't run. Pushrod draws through SDL, so Chassis's **target catalog** lists the platforms SDL builds for, and that list differs between [SDL2 and SDL3](projects-and-resources.md). The catalog is the data file `chassis/data/targets.toml`, embedded in Chassis.

```mermaid
flowchart LR
    file["targets.toml"] --> chassis["Chassis: targets of the project's backend"]
    file --> check["scripts/check_targets.py"]
    ci["CI matrix"] --> check
    check -->|"a Supported target is not tested"| fail["The check fails"]
```

## Levels

- **Supported**: tested in Pushrod's CI.
- **Community**: builds, but is not tested in CI.
- **Experimental**: Pushrod may need work before it runs.

## What an entry records

| Field | Meaning |
|---|---|
| Triple and name | The Rust target triple, and the name Chassis shows. |
| Level | Supported, Community, or Experimental. |
| Minimum OS | The stricter of SDL's minimum and Rust's minimum for that target; the file records both (`sdl_min_os`, `rust_min_os`). |
| Built with | Plain Cargo (native), `cargo-zigbuild`, `cargo-xwin`, `cross`, or a Mac only. |
| Run with | Native, Wine, QEMU, a device, or not from here. |

## SDL2

| Target | Triple | Level | Minimum OS | Built with | Run with |
|---|---|---|---|---|---|
| Windows x64 | `x86_64-pc-windows-msvc` | Supported | Windows 10 | cargo-xwin | native, Wine |
| Windows ARM64 | `aarch64-pc-windows-msvc` | Supported | Windows 10 | cargo-xwin | native, device |
| macOS Apple Silicon | `aarch64-apple-darwin` | Supported | macOS 11 | Mac only | native |
| macOS Intel | `x86_64-apple-darwin` | Supported | macOS 10.12 | Mac only | native |
| Linux x64 | `x86_64-unknown-linux-gnu` | Supported | glibc 2.17 | cargo-zigbuild | native, QEMU |
| Linux ARM64 | `aarch64-unknown-linux-gnu` | Supported | glibc 2.17 | cargo-zigbuild | QEMU, device |
| Linux ARMv7 | `armv7-unknown-linux-gnueabihf` | Community | glibc 2.17 | cargo-zigbuild | QEMU, device |
| FreeBSD x64 | `x86_64-unknown-freebsd` | Community | FreeBSD 13 | cross | device |
| Android ARM64 | `aarch64-linux-android` | Experimental | Android 7.0 (API 24) | cross | device |
| iOS | `aarch64-apple-ios` | Experimental | iOS 10 | Mac only | device |
| WebAssembly (Emscripten) | `wasm32-unknown-emscripten` | Experimental | A browser with WebAssembly | cross | device |
| Windows x86 (32-bit) | `i686-pc-windows-msvc` | Community | Windows 10 | cargo-xwin | native, Wine |

## SDL3

| Target | Triple | Level | Minimum OS | Built with | Run with |
|---|---|---|---|---|---|
| Windows x64 | `x86_64-pc-windows-msvc` | Supported | Windows 10 | cargo-xwin | native, Wine |
| Windows ARM64 | `aarch64-pc-windows-msvc` | Supported | Windows 10 | cargo-xwin | native, device |
| macOS Apple Silicon | `aarch64-apple-darwin` | Supported | macOS 11 | Mac only | native |
| macOS Intel | `x86_64-apple-darwin` | Supported | macOS 10.14 | Mac only | native |
| Linux x64 | `x86_64-unknown-linux-gnu` | Supported | glibc 2.17 | cargo-zigbuild | native, QEMU |
| Linux ARM64 | `aarch64-unknown-linux-gnu` | Supported | glibc 2.17 | cargo-zigbuild | QEMU, device |
| Linux ARMv7 | `armv7-unknown-linux-gnueabihf` | Community | glibc 2.17 | cargo-zigbuild | QEMU, device |
| FreeBSD x64 | `x86_64-unknown-freebsd` | Community | FreeBSD 13 | cross | device |
| Android ARM64 | `aarch64-linux-android` | Experimental | Android 7.0 (API 24) | cross | device |
| iOS | `aarch64-apple-ios` | Experimental | iOS 12 | Mac only | device |
| WebAssembly (Emscripten) | `wasm32-unknown-emscripten` | Experimental | A browser with WebAssembly | cross | device |

SDL3 drops macOS before 10.14, UWP, and OS/2, so they are not offered for the SDL3 backend, and SDL3 has no 32-bit Windows entry.

## Left out on purpose

Game consoles are not offered: their SDKs are under NDA. Vintage machines such as the Atari ST are in Pushrod's research backlog, not the catalog.

## Kept in step with CI

Every Supported target names the CI runner that tests it (`ci`). `python3 scripts/check_targets.py` fails when `.github/workflows/ci.yml` has no such runner, so a target can't be called Supported without being tested.
