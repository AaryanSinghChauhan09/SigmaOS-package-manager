# SigmaOS-package-manager — Status, Connections & Agent Rules

> **Inspected:** 2026-12-12 · **License:** GPL-3.0-or-later · **Maturity:** Alpha

## Current working status

- **Purpose:** a package-backend interface and transaction engine for SigmaOS components.
- **Implemented:** a CLI for package listing/install/remove/upgrade; explicit pacman and Debian-compatible APT adapters selectable through `SystemPackageBackend`; deterministic memory backend; dependency resolver; operation journal; fail-fast command and output handling.
- **APT boundary:** `AptBackend` queries fully installed package names and versions with `dpkg-query`; install, remove, and versioned upgrade operations run through `apt-get`. It excludes removed packages that retain configuration files. Commands use argv directly, validate package selectors, and do not enable unauthenticated packages.
- **Selection policy:** the crate does not auto-detect or switch the host distribution. Callers must explicitly choose a backend.
- **Verification:** offline Cargo suite passes (71 library tests, 7 CLI tests, and 1 integration test); formatting, clippy, and build checks pass. System package changes were not run against the host.
- **Known limitation:** The new CLI uses the shared backend API, but the older high-level `PackageQuery`/`PackageCommand` facade still exposes only its pacman implementation. Multi-operation rollback is compensating and best-effort, not a snapshot restore.

## Connection status

- **Component dependencies:** `SigmaOS-apt-get`, `SigmaOS-dpkg-query`, and `SigmaOS-pacman` provide the system command boundaries used by the backend adapters.
- **Fleet connector:** `SigmaOS` owns the component registry and shell integration.
- **Wiki:** the central component page is generated from `COMPONENTS.toml`; implementation details remain owned by this repository.
- **Working-tree and branch status:** use `git status --short` and `git branch -avv`; generated connection details are recorded in `AI-AGENT-STATUS.md`.

## Rules for future agents

- Read this file, `AGENTS.md`, and `COMPONENT.toml` before changing package behavior.
- Keep backend selection explicit. Never install, remove, or switch package sources as a detection side effect.
- Use argv-based process calls; never interpolate package selectors into a shell command.
- Fail closed when package-query tools fail or return malformed output. Never represent query failure as an empty installed set.
- Keep the public backend interface independent of a specific package tool. Add adapters only for supported SigmaOS targets.
- Tests must use an injected command runner and must not mutate the host package database. Cover successful calls, nonzero exits, malformed output, and option-injection edge cases with Arrange-Act-Assert tests.
- Do not claim system integration, atomic rollback, cross-distribution support, or production maturity without CI and target-system evidence.
- Preserve `#![forbid(unsafe_code)]`, GPL-3.0-or-later, secure defaults, and a single `main` branch after tested feature work is merged.
- Update `COMPONENT.toml`, `CHANGELOG.md`, this status, the component Wiki, and the connector registry together when interfaces or dependencies change.

## Development roadmap

1. Integrate the shared adapters into the high-level query and command facade, removing duplicate package-tool handling.
2. Run non-mutating integration checks in supported package-system environments.
3. Define and test exact rollback semantics before describing multi-package operations as atomic.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Beta`
- **Next milestone:** Consolidate the legacy high-level package query and command facade onto the shared backend API.
- **Test evidence:** cargo test: 78 lib + 8 integration tests incl. deb822 Packages-index/Depends parsing feeding DependencyResolver, APT/pacman backend adapters; CI green (run 51561762675); clippy/fmt clean
- Declared next milestone: Consolidate the legacy high-level package query and command facade onto the shared backend API.
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
