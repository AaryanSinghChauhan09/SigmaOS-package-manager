//! Package backend abstraction.
//!
//! The transaction engine never touches the system directly: it issues
//! operations to a [`PackageBackend`]. [`MemoryBackend`] is a deterministic
//! in-memory implementation for tests and dry-runs; [`PacmanBackend`] and
//! [`AptBackend`] adapt native package tools to one transaction interface.

use std::collections::{BTreeMap, BTreeSet};

/// Error type for backend operations.
#[derive(Debug, Clone, PartialEq)]
pub enum BackendError {
    /// Package is not known to the backend.
    UnknownPackage(String),
    /// Operation conflicts with installed state (e.g. removing absent pkg).
    Conflict(String),
    /// Invalid package name or version supplied by the caller.
    InvalidInput(String),
    /// External tool failed; carries stderr.
    ToolFailed { tool: String, stderr: String },
}

impl std::fmt::Display for BackendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BackendError::UnknownPackage(p) => write!(f, "unknown package: {}", p),
            BackendError::Conflict(m) => write!(f, "conflict: {}", m),
            BackendError::InvalidInput(m) => write!(f, "invalid input: {}", m),
            BackendError::ToolFailed { tool, stderr } => {
                write!(f, "{} failed: {}", tool, stderr.trim())
            }
        }
    }
}

impl std::error::Error for BackendError {}

/// A snapshot of installed package name -> version.
pub type InstalledSet = BTreeMap<String, String>;

/// Performs actual package mutations. Implementations must be atomic per
/// call or document their failure semantics.
pub trait PackageBackend {
    /// Packages currently installed (name -> version).
    fn installed(&mut self) -> Result<InstalledSet, BackendError>;

    /// Install `name` (optionally at `version` constraint).
    fn install(&mut self, name: &str, version: Option<&str>) -> Result<(), BackendError>;

    /// Remove `name`.
    fn remove(&mut self, name: &str) -> Result<(), BackendError>;

    /// Upgrade `name` from `old` to `new`.
    fn upgrade(&mut self, name: &str, old: &str, new: &str) -> Result<(), BackendError>;

    /// Backend identifier for logs (`memory`, `pacman`, ...).
    fn name(&self) -> &'static str;
}

/// Deterministic in-memory backend. Versions are opaque strings; `install`
/// records `"installed"` unless a version is supplied.
#[derive(Debug, Default)]
pub struct MemoryBackend {
    /// Installed set.
    pub packages: InstalledSet,
    /// Every mutating call, in order, for assertions.
    pub log: Vec<String>,
}

impl MemoryBackend {
    /// Empty backend.
    pub fn new() -> Self {
        Self::default()
    }

    /// Pre-seed an installed package (test helper).
    pub fn seed(&mut self, name: &str, version: &str) {
        self.packages.insert(name.to_string(), version.to_string());
    }
}

impl PackageBackend for MemoryBackend {
    fn installed(&mut self) -> Result<InstalledSet, BackendError> {
        Ok(self.packages.clone())
    }

    fn install(&mut self, name: &str, version: Option<&str>) -> Result<(), BackendError> {
        if self.packages.contains_key(name) {
            return Err(BackendError::Conflict(format!(
                "{} already installed",
                name
            )));
        }
        let v = version.unwrap_or("installed").to_string();
        self.packages.insert(name.to_string(), v);
        self.log.push(format!("install {}", name));
        Ok(())
    }

    fn remove(&mut self, name: &str) -> Result<(), BackendError> {
        if self.packages.remove(name).is_none() {
            return Err(BackendError::UnknownPackage(name.to_string()));
        }
        self.log.push(format!("remove {}", name));
        Ok(())
    }

    fn upgrade(&mut self, name: &str, old: &str, new: &str) -> Result<(), BackendError> {
        match self.packages.get(name) {
            Some(v) if v == old => {
                self.packages.insert(name.to_string(), new.to_string());
                self.log.push(format!("upgrade {} {}->{}", name, old, new));
                Ok(())
            }
            Some(v) => Err(BackendError::Conflict(format!(
                "{} is at {} not {}",
                name, v, old
            ))),
            None => Err(BackendError::UnknownPackage(name.to_string())),
        }
    }

    fn name(&self) -> &'static str {
        "memory"
    }
}

/// pacman/libalpm-backed backend for Arch-based SigmaOS systems.
///
/// Uses `pacman -S/-R/-Syu`-style invocations through a command runner so it
/// stays testable; defaults to `std::process::Command` via [`SystemRunner`].
pub struct PacmanBackend<R = SystemRunner> {
    /// Command runner (injectable for tests).
    pub runner: R,
    /// Extra flags always passed (e.g. `--noconfirm --needed`).
    pub default_flags: Vec<String>,
}

/// Captured result of one external package-tool invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutput {
    /// Process exit code, or `-1` when terminated without one.
    pub status: i32,
    /// Standard output.
    pub stdout: String,
    /// Standard error.
    pub stderr: String,
}

/// Runs a program with argv, without invoking a shell.
pub trait CommandRunner {
    /// Execute and capture result.
    fn run(&mut self, prog: &str, args: &[String]) -> Result<CommandOutput, String>;

    /// Run a mutation while allowing the system tool to display its progress.
    fn run_mutation(&mut self, prog: &str, args: &[String]) -> Result<CommandOutput, String> {
        self.run(prog, args)
    }
}

/// True when `prog` resolves on PATH.
fn on_path(prog: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| {
        std::env::split_paths(&paths).any(|d| {
            let c = d.join(prog);
            c.is_file()
        })
    })
}

/// Real runner using `std::process::Command`.
#[derive(Debug, Default)]
pub struct SystemRunner;

impl CommandRunner for SystemRunner {
    fn run(&mut self, prog: &str, args: &[String]) -> Result<CommandOutput, String> {
        let out = std::process::Command::new(prog)
            .args(args)
            .output()
            .map_err(|e| e.to_string())?;
        Ok(CommandOutput {
            status: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }

    fn run_mutation(&mut self, prog: &str, args: &[String]) -> Result<CommandOutput, String> {
        let status = std::process::Command::new(prog)
            .args(args)
            .status()
            .map_err(|e| e.to_string())?;
        Ok(CommandOutput {
            status: status.code().unwrap_or(-1),
            stdout: String::new(),
            stderr: String::new(),
        })
    }
}

impl<R: CommandRunner> PacmanBackend<R> {
    /// New backend with a runner and no extra flags.
    pub fn new(runner: R) -> Self {
        Self {
            runner,
            default_flags: vec!["--noconfirm".into(), "--needed".into()],
        }
    }

    fn program(&self) -> &'static str {
        if on_path("sigmaos-pacman") {
            "sigmaos-pacman"
        } else {
            "pacman"
        }
    }

    fn pacman(&mut self, args: &[String]) -> Result<(), BackendError> {
        // Insert default flags after the operation subcommand.
        let mut full = vec![args[0].clone()];
        full.extend(self.default_flags.iter().cloned());
        full.extend(args[1..].iter().cloned());
        // Prefer sigmaos-pacman — it accepts pacman-style flags natively.
        let prog = self.program();
        let output =
            self.runner
                .run_mutation(prog, &full)
                .map_err(|e| BackendError::ToolFailed {
                    tool: prog.into(),
                    stderr: e,
                })?;
        if output.status != 0 {
            return Err(BackendError::ToolFailed {
                tool: prog.into(),
                stderr: output.stderr,
            });
        }
        Ok(())
    }
}

impl<R: CommandRunner> PackageBackend for PacmanBackend<R> {
    fn installed(&mut self) -> Result<InstalledSet, BackendError> {
        let prog = self.program();
        let output =
            self.runner
                .run(prog, &["-Q".into()])
                .map_err(|stderr| BackendError::ToolFailed {
                    tool: prog.into(),
                    stderr,
                })?;
        if output.status != 0 {
            return Err(BackendError::ToolFailed {
                tool: prog.into(),
                stderr: output.stderr,
            });
        }

        let mut packages = InstalledSet::new();
        for line in output.stdout.lines().filter(|line| !line.trim().is_empty()) {
            let mut fields = line.split_whitespace();
            let (Some(name), Some(version)) = (fields.next(), fields.next()) else {
                return Err(BackendError::ToolFailed {
                    tool: prog.into(),
                    stderr: format!("malformed package query row: {line}"),
                });
            };
            if fields.next().is_some() || packages.insert(name.into(), version.into()).is_some() {
                return Err(BackendError::ToolFailed {
                    tool: prog.into(),
                    stderr: format!("malformed or duplicate package query row: {line}"),
                });
            }
        }
        Ok(packages)
    }

    fn install(&mut self, name: &str, version: Option<&str>) -> Result<(), BackendError> {
        let package = pacman_package_spec(name, version)?;
        self.pacman(&["-S".into(), "--".into(), package])
    }

    fn remove(&mut self, name: &str) -> Result<(), BackendError> {
        self.pacman(&["-R".into(), "--".into(), name.to_string()])
    }

    fn upgrade(&mut self, name: &str, _old: &str, new: &str) -> Result<(), BackendError> {
        let package = pacman_package_spec(name, Some(new))?;
        self.pacman(&["-S".into(), "--".into(), package])
    }

    fn name(&self) -> &'static str {
        "pacman"
    }
}

/// Debian package backend using `apt-get` for mutations and `dpkg-query` for
/// installed-state reads. All invocations use argv directly, never a shell.
pub struct AptBackend<R = SystemRunner> {
    /// Injectable process runner for deterministic tests.
    pub runner: R,
    /// Executable used for package mutations.
    pub apt_get: String,
    /// Executable used to query installed packages.
    pub dpkg_query: String,
}

impl<R: CommandRunner> AptBackend<R> {
    /// Construct an APT backend using the standard executable names.
    pub fn new(runner: R) -> Self {
        Self::with_programs(runner, "apt-get", "dpkg-query")
    }

    /// Construct an APT backend with explicit executable paths.
    pub fn with_programs(
        runner: R,
        apt_get: impl Into<String>,
        dpkg_query: impl Into<String>,
    ) -> Self {
        Self {
            runner,
            apt_get: apt_get.into(),
            dpkg_query: dpkg_query.into(),
        }
    }

    fn invoke(&mut self, tool: &str, args: &[String]) -> Result<CommandOutput, BackendError> {
        let output = self
            .runner
            .run(tool, args)
            .map_err(|stderr| BackendError::ToolFailed {
                tool: tool.into(),
                stderr,
            })?;
        if output.status != 0 {
            return Err(BackendError::ToolFailed {
                tool: tool.into(),
                stderr: if output.stderr.trim().is_empty() {
                    format!("exit status {}", output.status)
                } else {
                    output.stderr
                },
            });
        }
        Ok(output)
    }

    fn invoke_mutation(&mut self, tool: &str, args: &[String]) -> Result<(), BackendError> {
        let output =
            self.runner
                .run_mutation(tool, args)
                .map_err(|stderr| BackendError::ToolFailed {
                    tool: tool.into(),
                    stderr,
                })?;
        if output.status != 0 {
            return Err(BackendError::ToolFailed {
                tool: tool.into(),
                stderr: if output.stderr.trim().is_empty() {
                    format!("exit status {}", output.status)
                } else {
                    output.stderr
                },
            });
        }
        Ok(())
    }

    fn install_spec(name: &str, version: Option<&str>) -> Result<String, BackendError> {
        validate_deb_package_name(name)?;
        if let Some(version) = version {
            validate_deb_version(version)?;
            Ok(format!("{name}={version}"))
        } else {
            Ok(name.to_string())
        }
    }

    fn apt_args(command: &str, package: Option<String>, only_upgrade: bool) -> Vec<String> {
        let mut args = vec!["--assume-yes".into(), "--no-install-recommends".into()];
        if only_upgrade {
            args.push("--only-upgrade".into());
        }
        args.push(command.into());
        args.push("--".into());
        if let Some(package) = package {
            args.push(package);
        }
        args
    }
}

impl<R: CommandRunner> PackageBackend for AptBackend<R> {
    fn installed(&mut self) -> Result<InstalledSet, BackendError> {
        let query = self.dpkg_query.clone();
        let output = self.invoke(
            &query,
            &[
                "-W".into(),
                "-f=${db:Status-Abbrev}\\t${binary:Package}\\t${Version}\\n".into(),
            ],
        )?;
        let mut packages = InstalledSet::new();
        for line in output.stdout.lines().filter(|line| !line.is_empty()) {
            let mut fields = line.split('\t');
            let (Some(status), Some(name), Some(version)) =
                (fields.next(), fields.next(), fields.next())
            else {
                return Err(BackendError::ToolFailed {
                    tool: query,
                    stderr: format!("malformed package query row: {line}"),
                });
            };
            if fields.next().is_some()
                || status.trim().is_empty()
                || name.is_empty()
                || version.is_empty()
            {
                return Err(BackendError::ToolFailed {
                    tool: query,
                    stderr: format!("malformed package query row: {line}"),
                });
            }
            if status.trim() != "ii" {
                continue;
            }
            if packages.insert(name.into(), version.into()).is_some() {
                return Err(BackendError::ToolFailed {
                    tool: query,
                    stderr: format!("duplicate installed package query row: {line}"),
                });
            }
        }
        Ok(packages)
    }

    fn install(&mut self, name: &str, version: Option<&str>) -> Result<(), BackendError> {
        let package = Self::install_spec(name, version)?;
        let apt_get = self.apt_get.clone();
        self.invoke_mutation(&apt_get, &Self::apt_args("install", Some(package), false))
    }

    fn remove(&mut self, name: &str) -> Result<(), BackendError> {
        validate_deb_package_name(name)?;
        let apt_get = self.apt_get.clone();
        self.invoke_mutation(
            &apt_get,
            &Self::apt_args("remove", Some(name.into()), false),
        )
    }

    fn upgrade(&mut self, name: &str, _old: &str, new: &str) -> Result<(), BackendError> {
        let package = Self::install_spec(name, Some(new))?;
        let apt_get = self.apt_get.clone();
        self.invoke_mutation(&apt_get, &Self::apt_args("install", Some(package), true))
    }

    fn name(&self) -> &'static str {
        "apt"
    }
}

/// Explicitly selected system package backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendKind {
    /// Use `apt-get` and `dpkg-query`.
    Apt,
    /// Use the pacman-compatible package tool.
    Pacman,
}

/// Convenience adapter that selects one native backend without probing or
/// changing the host distribution.
pub enum SystemPackageBackend {
    /// Debian-compatible package backend.
    Apt(AptBackend),
    /// Arch-based package backend.
    Pacman(PacmanBackend),
}

impl SystemPackageBackend {
    /// Construct the requested backend. Selection is explicit and does not
    /// fall back to a different package database when a tool is unavailable.
    pub fn new(kind: BackendKind) -> Self {
        match kind {
            BackendKind::Apt => Self::Apt(AptBackend::new(SystemRunner)),
            BackendKind::Pacman => Self::Pacman(PacmanBackend::new(SystemRunner)),
        }
    }
}

impl PackageBackend for SystemPackageBackend {
    fn installed(&mut self) -> Result<InstalledSet, BackendError> {
        match self {
            Self::Apt(backend) => backend.installed(),
            Self::Pacman(backend) => backend.installed(),
        }
    }

    fn install(&mut self, name: &str, version: Option<&str>) -> Result<(), BackendError> {
        match self {
            Self::Apt(backend) => backend.install(name, version),
            Self::Pacman(backend) => backend.install(name, version),
        }
    }

    fn remove(&mut self, name: &str) -> Result<(), BackendError> {
        match self {
            Self::Apt(backend) => backend.remove(name),
            Self::Pacman(backend) => backend.remove(name),
        }
    }

    fn upgrade(&mut self, name: &str, old: &str, new: &str) -> Result<(), BackendError> {
        match self {
            Self::Apt(backend) => backend.upgrade(name, old, new),
            Self::Pacman(backend) => backend.upgrade(name, old, new),
        }
    }

    fn name(&self) -> &'static str {
        match self {
            Self::Apt(_) => "apt",
            Self::Pacman(_) => "pacman",
        }
    }
}

fn validate_deb_package_name(name: &str) -> Result<(), BackendError> {
    let (package, architecture) = name.split_once(':').unwrap_or((name, ""));
    let has_architecture = name.contains(':');
    let valid_part = |value: &str, extra: &str| {
        let mut bytes = value.bytes();
        bytes
            .next()
            .is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
            && bytes.all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || extra.contains(byte as char)
            })
    };
    if !valid_part(package, "+.-")
        || (has_architecture && !valid_part(architecture, "-"))
        || architecture.contains(':')
    {
        return Err(BackendError::InvalidInput(format!(
            "invalid Debian package selector: {name}"
        )));
    }
    Ok(())
}

fn validate_deb_version(version: &str) -> Result<(), BackendError> {
    if version.is_empty()
        || !version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || ".+:~_-".contains(byte as char))
    {
        return Err(BackendError::InvalidInput(format!(
            "invalid Debian package version: {version}"
        )));
    }
    Ok(())
}

fn pacman_package_spec(name: &str, version: Option<&str>) -> Result<String, BackendError> {
    let mut segments = name.split('/');
    let first = segments.next().unwrap_or_default();
    let second = segments.next();
    let valid_name = |value: &str| {
        let mut bytes = value.bytes();
        bytes
            .next()
            .is_some_and(|byte| byte.is_ascii_alphanumeric())
            && bytes.all(|byte| byte.is_ascii_alphanumeric() || "@._+-".contains(byte as char))
    };
    if !valid_name(first)
        || second.is_some_and(|value| !valid_name(value))
        || segments.next().is_some()
    {
        return Err(BackendError::InvalidInput(format!(
            "invalid pacman package selector: {name}"
        )));
    }
    if let Some(version) = version {
        if version.is_empty()
            || !version
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || ".:+~_-".contains(byte as char))
        {
            return Err(BackendError::InvalidInput(format!(
                "invalid pacman package version: {version}"
            )));
        }
        Ok(format!("{name}={version}"))
    } else {
        Ok(name.to_string())
    }
}

/// Set of package names for conflict checking.
pub type NameSet = BTreeSet<String>;

#[cfg(test)]
mod tests {
    use super::*;

    // AAA: install/remove roundtrip on memory backend.
    #[test]
    fn memory_install_remove() {
        let mut b = MemoryBackend::new();
        b.install("vim", None).unwrap();
        assert!(b.packages.contains_key("vim"));
        b.remove("vim").unwrap();
        assert!(!b.packages.contains_key("vim"));
        assert!(b.remove("vim").is_err());
    }

    // AAA: double install conflicts.
    #[test]
    fn double_install_conflicts() {
        let mut b = MemoryBackend::new();
        b.install("a", None).unwrap();
        assert!(matches!(
            b.install("a", None),
            Err(BackendError::Conflict(_))
        ));
    }

    // AAA: upgrade requires matching old version.
    #[test]
    fn upgrade_checks_old_version() {
        let mut b = MemoryBackend::new();
        b.seed("p", "1.0");
        assert!(b.upgrade("p", "2.0", "3.0").is_err());
        b.upgrade("p", "1.0", "2.0").unwrap();
        assert_eq!(b.packages["p"], "2.0");
    }

    // AAA: pacman backend builds correct argv via fake runner.
    #[test]
    fn pacman_builds_argv() {
        struct FakeRunner;
        impl CommandRunner for FakeRunner {
            fn run(&mut self, prog: &str, args: &[String]) -> Result<CommandOutput, String> {
                assert!(prog == "pacman" || prog == "sigmaos-pacman");
                assert_eq!(args[0], "-S");
                assert!(args.contains(&"--noconfirm".to_string()));
                assert_eq!(args.last().unwrap(), "foo");
                Ok(CommandOutput {
                    status: 0,
                    stdout: String::new(),
                    stderr: String::new(),
                })
            }
        }
        let mut b = PacmanBackend::new(FakeRunner);
        b.install("foo", None).unwrap();
    }

    #[test]
    fn pacman_install_honors_requested_version() {
        struct VersionRunner;
        impl CommandRunner for VersionRunner {
            fn run(&mut self, _prog: &str, args: &[String]) -> Result<CommandOutput, String> {
                assert_eq!(args.last().unwrap(), "foo=1.2.3-4");
                Ok(CommandOutput {
                    status: 0,
                    stdout: String::new(),
                    stderr: String::new(),
                })
            }
        }
        let mut backend = PacmanBackend::new(VersionRunner);

        backend.install("foo", Some("1.2.3-4")).unwrap();
    }

    // AAA: pacman failure surfaces stderr.
    #[test]
    fn pacman_failure_is_tool_failed() {
        struct BadRunner;
        impl CommandRunner for BadRunner {
            fn run(&mut self, _p: &str, _a: &[String]) -> Result<CommandOutput, String> {
                Ok(CommandOutput {
                    status: 1,
                    stdout: String::new(),
                    stderr: "error: target not found".into(),
                })
            }
        }
        let mut b = PacmanBackend::new(BadRunner);
        let err = b.install("ghost", None).unwrap_err();
        assert!(matches!(err, BackendError::ToolFailed { .. }));
    }

    struct RecordingRunner {
        output: CommandOutput,
        calls: Vec<(String, Vec<String>)>,
    }

    impl RecordingRunner {
        fn returning(stdout: &str) -> Self {
            Self {
                output: CommandOutput {
                    status: 0,
                    stdout: stdout.into(),
                    stderr: String::new(),
                },
                calls: Vec::new(),
            }
        }
    }

    impl CommandRunner for RecordingRunner {
        fn run(&mut self, prog: &str, args: &[String]) -> Result<CommandOutput, String> {
            self.calls.push((prog.into(), args.to_vec()));
            Ok(self.output.clone())
        }
    }

    #[test]
    fn apt_installed_parses_binary_package_names_and_versions() {
        let runner = RecordingRunner::returning(
            "ii \tlibc6:amd64\t2.36-9\nrc \told-package\t1.0\nii \tapt\t2.6.1\n",
        );
        let mut backend = AptBackend::new(runner);

        let installed = backend.installed().unwrap();

        assert_eq!(installed["libc6:amd64"], "2.36-9");
        assert_eq!(installed["apt"], "2.6.1");
        assert!(!installed.contains_key("old-package"));
        assert_eq!(backend.runner.calls[0].0, "dpkg-query");
        assert_eq!(backend.runner.calls[0].1[0], "-W");
        assert_eq!(
            backend.runner.calls[0].1[1],
            "-f=${db:Status-Abbrev}\\t${binary:Package}\\t${Version}\\n"
        );
    }

    #[test]
    fn apt_install_uses_noninteractive_safe_argv_and_version() {
        let runner = RecordingRunner::returning("");
        let mut backend = AptBackend::new(runner);

        backend.install("editor:amd64", Some("1:2.3-4")).unwrap();

        let (tool, args) = &backend.runner.calls[0];
        assert_eq!(tool, "apt-get");
        assert_eq!(
            args,
            &[
                "--assume-yes",
                "--no-install-recommends",
                "install",
                "--",
                "editor:amd64=1:2.3-4"
            ]
        );
    }

    #[test]
    fn apt_upgrade_limits_operation_to_named_package() {
        let runner = RecordingRunner::returning("");
        let mut backend = AptBackend::new(runner);

        backend.upgrade("editor", "1.0", "2.0").unwrap();

        assert_eq!(
            backend.runner.calls[0].1,
            [
                "--assume-yes",
                "--no-install-recommends",
                "--only-upgrade",
                "install",
                "--",
                "editor=2.0"
            ]
        );
    }

    #[test]
    fn apt_remove_uses_option_terminator() {
        let runner = RecordingRunner::returning("");
        let mut backend = AptBackend::new(runner);

        backend.remove("editor:amd64").unwrap();

        assert_eq!(
            backend.runner.calls[0].1,
            [
                "--assume-yes",
                "--no-install-recommends",
                "remove",
                "--",
                "editor:amd64"
            ]
        );
    }

    #[test]
    fn apt_rejects_invalid_selector_before_running_tool() {
        let runner = RecordingRunner::returning("");
        let mut backend = AptBackend::new(runner);

        assert!(backend.install("--simulate", None).is_err());
        assert!(backend.install("editor:", None).is_err());
        assert!(backend.runner.calls.is_empty());
    }

    #[test]
    fn apt_installed_fails_on_malformed_query_output() {
        let runner = RecordingRunner::returning("missing-version\n");
        let mut backend = AptBackend::new(runner);

        assert!(matches!(
            backend.installed(),
            Err(BackendError::ToolFailed { .. })
        ));
    }

    #[test]
    fn apt_failure_preserves_tool_error() {
        let mut runner = RecordingRunner::returning("");
        runner.output.status = 100;
        runner.output.stderr = "package database is locked".into();
        let mut backend = AptBackend::new(runner);

        let error = backend.install("editor", None).unwrap_err();

        assert_eq!(
            error,
            BackendError::ToolFailed {
                tool: "apt-get".into(),
                stderr: "package database is locked".into()
            }
        );
    }

    #[test]
    fn system_backend_uses_only_the_explicit_choice() {
        let apt = SystemPackageBackend::new(BackendKind::Apt);
        let pacman = SystemPackageBackend::new(BackendKind::Pacman);

        assert_eq!(apt.name(), "apt");
        assert_eq!(pacman.name(), "pacman");
    }
}
