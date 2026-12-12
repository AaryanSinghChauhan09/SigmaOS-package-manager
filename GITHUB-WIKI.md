# SigmaOS package manager — repository Wiki fallback

This page is the repository-hosted documentation while the dedicated GitHub Wiki is uninitialized. The source repository is the canonical fallback.

## Current status

- Maturity: Alpha.
- Rust library: package backend interface, injectable command runner, pacman and APT adapters, and a compensating transaction engine.
- CLI: `list`, `install`, `remove`, and versioned `upgrade`; every operation requires an explicit `--backend apt|pacman` selection.
- Installed-state queries fail on command or parse errors. APT state includes fully installed packages only.
- The adapters pass deterministic tests through injected runners. Host package mutations were not run as part of CI.
- Known boundary: the older high-level query/command facade still uses its pacman implementation. Multi-operation rollback is best-effort, not an atomic snapshot restore.

## Architecture and interfaces

`PackageBackend` separates transaction policy from package-tool mechanisms. `SystemPackageBackend` selects a concrete adapter explicitly; `MemoryBackend` provides isolated deterministic state for tests. Child processes receive argument vectors, package selectors are validated, and system mutations stream their native output. Missing tools and malformed query output are errors; the manager does not silently switch databases or distributions.

Example commands:

```sh
sigmaos-package-manager --backend apt list
sigmaos-package-manager --backend apt install editor --version 2.4-1
sigmaos-package-manager --backend pacman remove editor
```

## Connections

- Tool components: [APT adapter](https://github.com/AaryanSinghChauhan09/SigmaOS-apt-get), [dpkg adapter](https://github.com/AaryanSinghChauhan09/SigmaOS-dpkg), and [pacman adapter](https://github.com/AaryanSinghChauhan09/SigmaOS-pacman).
- Fleet registry and shell integration: [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS).
- The component contract is in [`COMPONENT.toml`](COMPONENT.toml); generated connection details are in [`AI-AGENT-STATUS.md`](AI-AGENT-STATUS.md).

## Rules for future agents

1. Read `AGENTS.md`, `COMPONENT.toml`, and this page before changing package behavior.
2. Keep backend selection explicit. Do not perform package operations as a detection side effect.
3. Use argument vectors, validate every package selector, and fail closed on tool and parse failures.
4. Keep system-command tests injected and isolated; never mutate the host package database from tests.
5. Use Arrange–Act–Assert tests for success, nonzero exits, malformed output, version handling, and option-injection cases.
6. Do not claim a distribution is supported until its adapter and CI evidence exist. Do not describe rollback as atomic without proof.
7. Keep public APIs stable, avoid duplicated backend logic, and update the manifest, changelog, status, connector registry, and this page together when contracts change.
8. Preserve GPL-3.0-or-later, `#![forbid(unsafe_code)]`, secure defaults, and one remote `main` branch.

## Development roadmap

1. Move the legacy query and command facade onto the shared backend API and remove duplicate pacman logic.
2. Add non-mutating integration checks in supported package environments.
3. Specify and fault-test rollback semantics before promising stronger transaction guarantees.

## Verification evidence

The merged implementation passed formatting, clippy with warnings denied, build, offline tests (79 tests), CLI help, shell syntax, dependency checks, and the SigmaOS fleet CI gate. See [`STATUS.md`](STATUS.md) for the fuller status record.
