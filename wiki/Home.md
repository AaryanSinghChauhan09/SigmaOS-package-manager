# SigmaOS Package Manager

This component provides package-tool adapters and a shared backend interface for SigmaOS components.

## Backends

- The pacman adapter supports the Arch-based edition.
- The APT adapter supports explicit Debian-compatible package operations through `apt-get` and reports fully installed package state through `dpkg-query`.
- The memory adapter supports deterministic tests and dry-run integrations.

Select a system backend explicitly with `SystemPackageBackend` and `BackendKind`. Both backends use argv without a shell and reject invalid package selectors. A missing selected tool is an error; the package manager does not silently switch to another package database.

## Current status

The CLI supports list, install, remove, and versioned upgrade operations after explicit backend selection. The APT and pacman adapters are covered by injected-runner tests. The older high-level query and command facade still uses its pacman implementation; consolidating it on the shared backend API is the next milestone. Live package mutation and exact rollback across a multi-operation transaction are not yet verified.

## Related components

- [SigmaOS apt-get adapter](SigmaOS-apt-get)
- [SigmaOS dpkg query adapter](SigmaOS-dpkg-query)
- [SigmaOS pacman adapter](SigmaOS-pacman)
- [SigmaOS connector and component registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
