# SigmaOS-package-manager

Package backend API with pacman and Debian-compatible APT adapters and a transaction engine.

**Status:** Beta · stability `alpha` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `package-backend-api`, `system-backend-selection`, `pacman-backend`, `apt-backend`, `package-transactions`
- **Depends on:** `SigmaOS-apt-get`, `SigmaOS-dpkg-query`, `SigmaOS-pacman`
- **Test evidence:** `cargo test: 78 lib + 8 integration tests incl. deb822 Packages-index/Depends parsing feeding DependencyResolver, APT/pacman backend adapters; CI green (run 51561762675); clippy/fmt clean`
- **Next milestone:** Consolidate the legacy high-level package query and command facade onto the shared backend API.

## Modules

- `backend`
- `config`
- `deb822`
- `engine`
- `error`
- `history`
- `journal`
- `resolver`
- `service`
- `sigmapackagemanager`
- `sigmapackagemanager2`
- `sigmapkg`
- `transaction`

## Overview

This repository contains the package backend API and transaction engine used by SigmaOS components.

## Backends

- `backend::PacmanBackend` runs package queries and operations through the system package tool used by the Arch-based edition.
- `backend::AptBackend` queries installed packages with `dpkg-query` and performs versioned install, removal, and upgrade operations with `apt-get` on Debian-compatible systems.
- `backend::MemoryBackend` provides deterministic package state for tests and dry-run integrations.

Both system backends use argument vectors instead of a shell. The APT adapter rejects malformed package selectors, ends option parsing before package names, and leaves unauthenticated-package overrides disabled. Select a backend explicitly; this crate does not silently change the host's package source or distribution.

For the transaction API, select `SystemPackageBackend::new(BackendKind::Apt)` or `SystemPackageBackend::new(BackendKind::Pacman)`. A missing selected tool is an error; there is no implicit cross-distribution fallback.

## Command-line interface

Backend selection is required for every system operation:

```sh
sigmaos-package-manager --backend apt list
sigmaos-package-manager --backend apt install editor --version 2.4-1
sigmaos-package-manager --backend pacman remove editor
```

Install, remove, and upgrade commands act on the host package database. The CLI does not invoke `sudo` automatically.

`TransactionEngine` applies operations through the `PackageBackend` interface. Its multi-operation rollback is compensating and best-effort; it is not a filesystem snapshot or a guarantee that every system package transaction can be restored exactly.

## Build and verify

```sh
cargo build
cargo test
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
```

Package-manager mutations affect the host when a system backend is selected. Tests use an injected command runner and never execute package mutations.

## Component contract

See [`COMPONENT.toml`](../COMPONENT.toml) for interfaces and dependencies, [`STATUS.md`](../STATUS.md) for current implementation boundaries, and the GitHub Wiki for component documentation.

## What's next

- Declared next milestone: Consolidate the legacy high-level package query and command facade onto the shared backend API.
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

*See `../README.md` for full documentation.*

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-package-manager)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
