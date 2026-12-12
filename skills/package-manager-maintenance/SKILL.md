# Package Manager Maintenance Skill

Use this guide when changing package adapters, package queries, transactions, or dependency integration in `SigmaOS-package-manager`.

## Read first

1. `AGENTS.md` for repository-wide rules.
2. `COMPONENT.toml` for the component contract and runtime dependencies.
3. `STATUS.md` for verified behavior, limitations, and the next milestone.
4. The backend implementation and tests before extending an existing interface.

## Boundaries

- Keep policy and backend selection explicit. Never switch the host package database as an automatic fallback.
- Keep command, query, and transaction interfaces narrow and independent of a specific package tool.
- Invoke system tools with argument vectors; never build a shell command from package names, versions, or configuration values.
- Validate package selectors before process execution and insert an option terminator before user-controlled package arguments.
- Treat a missing tool, unsuccessful exit, or malformed output as an error. Do not report a query failure as an empty installed set.
- Preserve the `#![forbid(unsafe_code)]` rule and secure package-authentication defaults.
- Keep APT, pacman-compatible, and memory adapters isolated behind `PackageBackend`; add a new adapter only for a supported SigmaOS target.
- Do not describe compensating rollback as atomic restore. A system package database can be left in a recovery-required state after tool failure.

## Verification

Before committing backend changes, run:

```sh
cargo fmt --all -- --check
cargo test --offline
cargo clippy --offline --all-targets --all-features -- -D warnings
cargo build --offline
bash -n tools-sigmaos.sh
./tools-sigmaos.sh check
```

Use an injected command runner in tests. Tests must not invoke real install, remove, upgrade, or database-refresh operations. Cover successful behavior, process failures, malformed output, invalid selectors, explicit backend selection, and transaction integration.
Keep CLI operations explicit about backend choice and test action parsing/execution with an in-memory backend. Never invoke `sudo` automatically.

## Keeping the fleet consistent

- Update `COMPONENT.toml`, `CHANGELOG.md`, `STATUS.md`, and this component skill when public backend behavior changes.
- Update the `SigmaOS` connector registry when `provides` or `depends_on` changes.
- Regenerate `AI-AGENT-STATUS.md` with `SigmaOS-meta/scripts/generate_agent_status.py`; do not hand-edit generated content.
- Update `wiki/Home.md` and the central generated component page from the connector registry.
- Merge tested feature work back to `main`, then remove its remote feature branch.
