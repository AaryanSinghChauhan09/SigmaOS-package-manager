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
    pub fn from_file(_path: &str) -> Result<Self> {
        Ok(Self::default())
    }
}
