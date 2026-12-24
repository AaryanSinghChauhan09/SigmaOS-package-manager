// SPDX-License-Identifier: GPL-3.0-or-later
//! deb822 control-format parsing for Debian package metadata.
//!
//! Parses `Packages`/`Sources` index stanzas (`Field: value` paragraphs
//! with whitespace continuation lines) and Debian `Depends`-style
//! dependency fields (comma-separated clauses, `|` alternatives,
//! `(>= version)` constraints, `[arch]` restrictions, `<profile>` build
//! profiles). Used to feed [`crate::resolver::DependencyResolver`] with
//! real repository metadata.

use std::collections::BTreeMap;

/// One parsed deb822 stanza: field name → joined value.
pub type Stanza = BTreeMap<String, String>;

/// Parse deb822 paragraphs separated by blank lines.
///
/// Continuation lines (leading whitespace) are appended to the previous
/// field with a single space. Lines before the first field are ignored.
pub fn parse_stanzas(text: &str) -> Result<Vec<Stanza>, String> {
    let mut stanzas = Vec::new();
    let mut current: Stanza = BTreeMap::new();
    let mut last_field: Option<String> = None;

    for (lineno, raw) in text.lines().enumerate() {
        if raw.trim().is_empty() {
            if !current.is_empty() {
                stanzas.push(std::mem::take(&mut current));
                last_field = None;
            }
            continue;
        }
        if raw.starts_with([' ', '\t']) {
            let Some(field) = &last_field else {
                return Err(format!(
                    "line {}: continuation before any field",
                    lineno + 1
                ));
            };
            let value = current.get_mut(field).expect("last_field is set");
            value.push(' ');
            value.push_str(raw.trim());
            continue;
        }
        let Some((field, value)) = raw.split_once(':') else {
            return Err(format!("line {}: expected 'Field: value'", lineno + 1));
        };
        let field = field.trim().to_string();
        if field.is_empty() {
            return Err(format!("line {}: empty field name", lineno + 1));
        }
        current.insert(field.clone(), value.trim().to_string());
        last_field = Some(field);
    }
    if !current.is_empty() {
        stanzas.push(current);
    }
    Ok(stanzas)
}

/// One alternative within a dependency clause (`a | b`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepAlternative {
    /// Package name.
    pub name: String,
    /// Raw version constraint including parentheses, e.g. `(>= 1.2)`, or None.
    pub constraint: Option<String>,
    /// Architecture restriction from `[...]`, or None.
    pub arch: Option<String>,
    /// Build-profile restriction from `<...>`, or None.
    pub profile: Option<String>,
}

/// One comma-separated clause of a Depends-style field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepClause {
    /// `|`-separated alternatives; any one satisfies the clause.
    pub alternatives: Vec<DepAlternative>,
}

/// Parse a Debian dependency field (`Depends`, `Pre-Depends`,
/// `Build-Depends`, ...) into clauses.
///
/// Grammar (simplified): `clause (, clause)*` where each clause is
/// `alt (| alt)*` and each alt is `name [(constraint)] [[arch]] [<profile>]`.
pub fn parse_depends(field: &str) -> Result<Vec<DepClause>, String> {
    let mut clauses = Vec::new();
    for (i, clause_str) in field.split(',').enumerate() {
        let mut alternatives = Vec::new();
        for alt_str in clause_str.split('|') {
            alternatives.push(parse_alternative(alt_str.trim(), i + 1)?);
        }
        clauses.push(DepClause { alternatives });
    }
    Ok(clauses)
}

fn parse_alternative(text: &str, clause_no: usize) -> Result<DepAlternative, String> {
    if text.is_empty() {
        return Err(format!(
            "dependency clause {}: empty alternative",
            clause_no
        ));
    }
    let mut rest = text;

    // Trailing <profile> restriction.
    let mut profile = None;
    if let Some(idx) = rest.find('<') {
        if !rest.ends_with('>') {
            return Err(format!("dependency '{text}': unterminated <profile>"));
        }
        profile = Some(rest[idx + 1..rest.len() - 1].to_string());
        rest = rest[..idx].trim_end();
    }

    // Trailing [arch] restriction.
    let mut arch = None;
    if let Some(idx) = rest.find('[') {
        if !rest.ends_with(']') {
            return Err(format!("dependency '{text}': unterminated [arch]"));
        }
        arch = Some(rest[idx + 1..rest.len() - 1].to_string());
        rest = rest[..idx].trim_end();
    }

    // Parenthesized version constraint.
    let mut constraint = None;
    let name_end = rest.find('(').unwrap_or(rest.len());
    let name = rest[..name_end].trim();
    if name.is_empty() {
        return Err(format!(
            "dependency clause {}: missing package name",
            clause_no
        ));
    }
    if name_end < rest.len() {
        if !rest.ends_with(')') {
            return Err(format!(
                "dependency '{text}': unterminated version constraint"
            ));
        }
        constraint = Some(rest[name_end..].to_string());
    }

    Ok(DepAlternative {
        name: name.to_string(),
        constraint,
        arch,
        profile,
    })
}

/// Extract package entries from a Debian `Packages` index file.
///
/// Each stanza needs `Package`; `Version`, `Depends`, and `Description`
/// are captured when present. Stanzas missing `Package` are skipped.
pub fn packages_index(text: &str) -> Result<Vec<crate::resolver::RepoPkg>, String> {
    let stanzas = parse_stanzas(text)?;
    let mut pkgs = Vec::new();
    for stanza in stanzas {
        let Some(name) = stanza.get("Package") else {
            continue;
        };
        let deps = match stanza.get("Depends") {
            Some(field) => parse_depends(field)?
                .into_iter()
                .filter_map(|clause| {
                    // Resolution works on names: prefer the first
                    // alternative that has no arch/profile restriction.
                    clause
                        .alternatives
                        .iter()
                        .find(|a| a.arch.is_none() && a.profile.is_none())
                        .or_else(|| clause.alternatives.first())
                        .map(|a| a.name.clone())
                })
                .collect(),
            None => Vec::new(),
        };
        pkgs.push(crate::resolver::RepoPkg {
            name: name.clone(),
            deps,
        });
    }
    Ok(pkgs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_stanzas_basic_fields_aaa() {
        // Arrange
        let text = "Package: foo\nVersion: 1.0\n\nPackage: bar\nVersion: 2.0\n";

        // Act
        let stanzas = parse_stanzas(text).unwrap();

        // Assert
        assert_eq!(stanzas.len(), 2);
        assert_eq!(stanzas[0]["Package"], "foo");
        assert_eq!(stanzas[1]["Version"], "2.0");
    }

    #[test]
    fn parse_stanzas_continuation_lines_aaa() {
        // Arrange
        let text = "Package: foo\nDescription: first line\n second line\n\tthird line\n";

        // Act
        let stanzas = parse_stanzas(text).unwrap();

        // Assert
        assert_eq!(
            stanzas[0]["Description"],
            "first line second line third line"
        );
    }

    #[test]
    fn parse_stanzas_missing_colon_fails_aaa() {
        // Arrange / Act
        let res = parse_stanzas("Package foo\n");

        // Assert
        assert!(res.unwrap_err().contains("Field: value"));
    }

    #[test]
    fn parse_depends_simple_and_versioned_aaa() {
        // Arrange / Act
        let clauses = parse_depends("libc6 (>= 2.36), libfoo | libbar").unwrap();

        // Assert
        assert_eq!(clauses.len(), 2);
        assert_eq!(clauses[0].alternatives[0].name, "libc6");
        assert_eq!(
            clauses[0].alternatives[0].constraint.as_deref(),
            Some("(>= 2.36)")
        );
        assert_eq!(clauses[1].alternatives.len(), 2);
        assert_eq!(clauses[1].alternatives[1].name, "libbar");
    }

    #[test]
    fn parse_depends_arch_and_profile_aaa() {
        // Arrange / Act
        let clauses = parse_depends("foo [amd64] <cross>").unwrap();

        // Assert
        let alt = &clauses[0].alternatives[0];
        assert_eq!(alt.name, "foo");
        assert_eq!(alt.arch.as_deref(), Some("amd64"));
        assert_eq!(alt.profile.as_deref(), Some("cross"));
    }

    #[test]
    fn parse_depends_empty_alternative_fails_aaa() {
        // Arrange / Act
        let res = parse_depends("foo, | bar");

        // Assert
        assert!(res.is_err());
    }

    #[test]
    fn packages_index_feeds_resolver_aaa() {
        // Arrange
        let text = "\
Package: app
Version: 1.0
Depends: liba (>= 1.0), libb | libc

Package: liba
Version: 1.2

Package: libb
Version: 0.9
";

        // Act
        let pkgs = packages_index(text).unwrap();
        let mut resolver = crate::resolver::DependencyResolver::new();
        for p in pkgs {
            resolver.register(p);
        }
        let order = resolver.resolve("app").unwrap();

        // Assert
        assert_eq!(order.first().map(String::as_str), Some("liba"));
        assert_eq!(order.last().map(String::as_str), Some("app"));
        assert!(order.contains(&"libb".to_string()));
    }
}
