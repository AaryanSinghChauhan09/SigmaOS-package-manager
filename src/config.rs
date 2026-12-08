use crate::error::{ComponentError, Result};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub enabled: bool,
    pub log_level: String,
    pub max_concurrent_installs: u32,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            log_level: "info".to_string(),
            max_concurrent_installs: 4,
        }
    }
}
impl Config {
    pub fn validate(&self) -> Result<()> {
        if self.log_level.is_empty() {
            return Err(ComponentError::Config(
                "log_level cannot be empty".to_string(),
            ));
        }
        Ok(())
    }
    /// Load configuration from a TOML file. Missing file is an error —
    /// callers that want defaults should use `Config::default()`.
    pub fn from_file(path: &str) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| ComponentError::Config(format!("cannot read {path}: {e}")))?;
        let cfg: Self = toml::from_str(&text)
            .map_err(|e| ComponentError::Config(format!("invalid TOML in {path}: {e}")))?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Serialize this configuration as TOML.
    pub fn to_toml(&self) -> Result<String> {
        toml::to_string(self)
            .map_err(|e| ComponentError::Config(format!("cannot serialize config: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_file_loads_toml() {
        let path =
            std::env::temp_dir().join(format!("sigmaos-pm-config-{}.toml", std::process::id()));
        std::fs::write(
            &path,
            "enabled = false\nlog_level = \"debug\"\nmax_concurrent_installs = 2\n",
        )
        .unwrap();
        let cfg = Config::from_file(path.to_str().unwrap()).unwrap();
        assert!(!cfg.enabled);
        assert_eq!(cfg.log_level, "debug");
        assert_eq!(cfg.max_concurrent_installs, 2);
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn from_file_missing_is_error() {
        assert!(Config::from_file("/nonexistent/sigmaos-pm.toml").is_err());
    }

    #[test]
    fn from_file_rejects_invalid_toml() {
        let path = std::env::temp_dir().join(format!("sigmaos-pm-bad-{}.toml", std::process::id()));
        std::fs::write(&path, "enabled = [unclosed\n").unwrap();
        assert!(Config::from_file(path.to_str().unwrap()).is_err());
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn to_toml_roundtrips() {
        let cfg = Config {
            enabled: false,
            log_level: "warn".to_string(),
            max_concurrent_installs: 8,
        };
        let text = cfg.to_toml().unwrap();
        let back: Config = toml::from_str(&text).unwrap();
        assert_eq!(back.log_level, "warn");
        assert_eq!(back.max_concurrent_installs, 8);
    }
}
