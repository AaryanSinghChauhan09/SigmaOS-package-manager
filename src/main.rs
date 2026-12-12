// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use std::io::{self, Write};
use std::process::ExitCode;

use sigmaos_package_manager::backend::{BackendKind, PackageBackend, SystemPackageBackend};

const USAGE: &str = "Usage:\n  sigmaos-package-manager --backend <apt|pacman> list\n  sigmaos-package-manager --backend <apt|pacman> install <package> [--version <version>]\n  sigmaos-package-manager --backend <apt|pacman> remove <package>\n  sigmaos-package-manager --backend <apt|pacman> upgrade <package> <version>\n  sigmaos-package-manager --help\n";

#[derive(Debug, PartialEq, Eq)]
enum Action {
    List,
    Install {
        package: String,
        version: Option<String>,
    },
    Remove {
        package: String,
    },
    Upgrade {
        package: String,
        version: String,
    },
}

#[derive(Debug, PartialEq, Eq)]
struct Invocation {
    backend: BackendKind,
    action: Action,
}

fn parse_args(args: &[String]) -> Result<Option<Invocation>, String> {
    if args == ["--help"] || args == ["-h"] {
        return Ok(None);
    }
    if args.first().map(String::as_str) != Some("--backend") {
        return Err("backend selection is required and must be explicit".into());
    }
    let backend = match args.get(1).map(String::as_str) {
        Some("apt") => BackendKind::Apt,
        Some("pacman") => BackendKind::Pacman,
        Some(_) => return Err("backend must be 'apt' or 'pacman'".into()),
        None => return Err("missing backend value".into()),
    };
    let command = args.get(2).map(String::as_str).ok_or("missing command")?;
    let tail = &args[3..];
    let action = match command {
        "list" if tail.is_empty() => Action::List,
        "install" if tail.len() == 1 => Action::Install {
            package: tail[0].clone(),
            version: None,
        },
        "install" if tail.len() == 3 && tail[1] == "--version" => Action::Install {
            package: tail[0].clone(),
            version: Some(tail[2].clone()),
        },
        "remove" if tail.len() == 1 => Action::Remove {
            package: tail[0].clone(),
        },
        "upgrade" if tail.len() == 2 => Action::Upgrade {
            package: tail[0].clone(),
            version: tail[1].clone(),
        },
        "list" | "install" | "remove" | "upgrade" => {
            return Err(format!("invalid arguments for '{command}'"));
        }
        _ => return Err(format!("unknown command: {command}")),
    };
    Ok(Some(Invocation { backend, action }))
}

fn execute<B: PackageBackend, W: Write>(
    backend: &mut B,
    action: Action,
    output: &mut W,
) -> Result<(), String> {
    match action {
        Action::List => {
            writeln!(output, "PACKAGE\tVERSION").map_err(|error| error.to_string())?;
            for (name, version) in backend.installed().map_err(|error| error.to_string())? {
                writeln!(output, "{name}\t{version}").map_err(|error| error.to_string())?;
            }
        }
        Action::Install { package, version } => {
            backend
                .install(&package, version.as_deref())
                .map_err(|error| error.to_string())?;
            writeln!(output, "installed {package}").map_err(|error| error.to_string())?;
        }
        Action::Remove { package } => {
            backend
                .remove(&package)
                .map_err(|error| error.to_string())?;
            writeln!(output, "removed {package}").map_err(|error| error.to_string())?;
        }
        Action::Upgrade { package, version } => {
            let installed = backend.installed().map_err(|error| error.to_string())?;
            let lookup_name = package.rsplit('/').next().unwrap_or(&package);
            let architecture_prefix = format!("{lookup_name}:");
            let current = installed
                .get(&package)
                .or_else(|| installed.get(lookup_name))
                .or_else(|| {
                    installed
                        .iter()
                        .find(|(name, _)| name.starts_with(&architecture_prefix))
                        .map(|(_, version)| version)
                })
                .ok_or_else(|| format!("package is not installed: {package}"))?;
            backend
                .upgrade(&package, current, &version)
                .map_err(|error| error.to_string())?;
            writeln!(output, "upgraded {package} to {version}")
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let invocation = match parse_args(&args) {
        Ok(Some(invocation)) => invocation,
        Ok(None) => {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(error) => {
            eprintln!("sigmaos-package-manager: {error}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };

    let mut backend = SystemPackageBackend::new(invocation.backend);
    match execute(&mut backend, invocation.action, &mut io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("sigmaos-package-manager: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sigmaos_package_manager::backend::MemoryBackend;

    #[test]
    fn requires_explicit_backend_selection() {
        let args = vec!["list".into()];

        let result = parse_args(&args);

        assert_eq!(
            result,
            Err("backend selection is required and must be explicit".into())
        );
    }

    #[test]
    fn parses_versioned_apt_install() {
        let args = vec![
            "--backend".into(),
            "apt".into(),
            "install".into(),
            "editor".into(),
            "--version".into(),
            "2.4-1".into(),
        ];

        let result = parse_args(&args).unwrap();

        assert_eq!(
            result,
            Some(Invocation {
                backend: BackendKind::Apt,
                action: Action::Install {
                    package: "editor".into(),
                    version: Some("2.4-1".into()),
                },
            })
        );
    }

    #[test]
    fn list_action_reads_backend_without_mutation() {
        let mut backend = MemoryBackend::new();
        backend.seed("runtime", "1.2");
        let mut output = Vec::new();

        execute(&mut backend, Action::List, &mut output).unwrap();

        assert_eq!(
            String::from_utf8(output).unwrap(),
            "PACKAGE\tVERSION\nruntime\t1.2\n"
        );
        assert!(backend.log.is_empty());
    }

    #[test]
    fn install_action_uses_selected_backend() {
        let mut backend = MemoryBackend::new();
        let mut output = Vec::new();

        execute(
            &mut backend,
            Action::Install {
                package: "runtime".into(),
                version: Some("1.2".into()),
            },
            &mut output,
        )
        .unwrap();

        assert_eq!(backend.packages["runtime"], "1.2");
        assert_eq!(String::from_utf8(output).unwrap(), "installed runtime\n");
    }

    #[test]
    fn remove_action_removes_from_selected_backend() {
        let mut backend = MemoryBackend::new();
        backend.seed("runtime", "1.2");
        let mut output = Vec::new();

        execute(
            &mut backend,
            Action::Remove {
                package: "runtime".into(),
            },
            &mut output,
        )
        .unwrap();

        assert!(!backend.packages.contains_key("runtime"));
        assert_eq!(String::from_utf8(output).unwrap(), "removed runtime\n");
    }

    #[test]
    fn upgrade_action_uses_current_version_for_backend() {
        let mut backend = MemoryBackend::new();
        backend.seed("runtime", "1.2");
        let mut output = Vec::new();

        execute(
            &mut backend,
            Action::Upgrade {
                package: "runtime".into(),
                version: "2.0".into(),
            },
            &mut output,
        )
        .unwrap();

        assert_eq!(backend.packages["runtime"], "2.0");
        assert_eq!(
            String::from_utf8(output).unwrap(),
            "upgraded runtime to 2.0\n"
        );
    }

    #[test]
    fn upgrade_requires_an_installed_package() {
        let mut backend = MemoryBackend::new();
        let mut output = Vec::new();

        let result = execute(
            &mut backend,
            Action::Upgrade {
                package: "runtime".into(),
                version: "2.0".into(),
            },
            &mut output,
        );

        assert_eq!(result, Err("package is not installed: runtime".into()));
        assert!(backend.log.is_empty());
    }
}
