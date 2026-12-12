# Changelog

## Unreleased

- Add an injectable Debian-compatible APT backend for installed-package queries, installs, removals, and versioned upgrades.
- Parse only fully installed package states from command output and fail closed on command or malformed-output errors instead of reporting an empty package set.
- Separate package arguments from tool options and reject invalid APT selectors before invoking system tools.
- Keep APT integration behind the existing package backend boundary; backend selection remains explicit.
- Query only fully installed APT packages, excluding removed entries with residual configuration.
- Honor version constraints in pacman backend installs and expose explicit system backend selection.
- Replace the service-state binary stub with an explicit-backend CLI for list, install, remove, and versioned upgrade operations.
- Replace the arithmetic integration smoke test with a transaction-engine integration check.
- Initialize the component workspace root before resolving sibling dependencies in `tools-sigmaos.sh`.
