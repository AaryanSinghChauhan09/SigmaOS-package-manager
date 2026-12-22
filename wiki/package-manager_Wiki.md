# SigmaOS-package-manager Component Wiki

Package backend API with pacman and Debian-compatible APT adapters and a transaction engine.

## Overview

SigmaOS-package-manager is a SigmaOS component. **Language:** rust · **Tier:** 3 · **Stability:** alpha

**Provides:** `package-backend-api`, `system-backend-selection`, `pacman-backend`, `apt-backend`, `package-transactions`

**Depends on:** `SigmaOS-apt-get` `SigmaOS-dpkg-query` `SigmaOS-pacman`

**License:** GPL-3.0-or-later · **Maturity:** Alpha

**Test evidence:** Offline Cargo tests cover injected APT and pacman command backends and the explicit-backend CLI; no privileged live package mutation test is run.

## Engineering principles

SigmaOS components follow fleet-wide rules: single responsibility,
fail-fast errors, secure defaults, SOLID/GRASP, DRY/KISS/YAGNI,
AAA + FIRST testing, SigmaOS identity only, GPL-3.0-or-later, and
`#![forbid(unsafe_code)]` outside kernel/driver modules.

## Development & verification

Run the build/test/lint gates before committing:

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

See `AGENTS.md` and `COMPONENT.toml` for the full contract and agent rules.

## Roadmap

**Next milestone:** Consolidate the legacy high-level package query and command facade onto the shared backend API.

## See Also

- [Home](Home.md)
- [SigmaOS connector](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet registry and hub

---

*This page summarizes registry metadata; implementation details are established from the component repository's source, CI, and release evidence.*
