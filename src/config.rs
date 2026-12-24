use anyhow::{Context, Result};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use serde::{Deserialize, Serialize};

use crate::get_config_file;

pub const CONFIG_OPTIONS: &[&str] = &["editor", "language", "show_description", "solutions_dir"];

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Config {
    pub editor: Option<String>,
    pub language: Option<String>,
    pub show_description: Option<bool>,
    /// Where `pick` writes problem files, and where `test` and `submit` look
    /// for a file that is not in the current directory. Absolute, `~`-prefixed
    /// and relative paths are accepted (relative ones resolve against the
    /// current directory); unset means the current directory.
    pub solutions_dir: Option<PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            editor: Some("nvim".to_string()),
            language: Some("python3".to_string()),
            show_description: Some(true),
            solutions_dir: None,
        }
    }
}

impl Config {
    pub fn new() -> Result<Self> {
        let config_path = get_config_file();
        if !config_path.exists() {
            Self::default().save_to_path(&config_path)?;
        }
        Self::from_path(&config_path)
    }

    pub fn save(&self) -> Result<()> {
        self.save_to_path(&get_config_file())
    }

    fn from_path(config_path: &Path) -> Result<Self> {
        let config_data = fs::read_to_string(config_path)
            .with_context(|| format!("Failed to read config file at {:?}", config_path))?;
        toml::from_str(&config_data).context("Failed to parse TOML config")
    }

    fn save_to_path(&self, config_path: &Path) -> Result<()> {
        if let Some(parent) = config_path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create config directory at {:?}", parent))?;
        }

        let config_data =
            toml::to_string_pretty(self).context("Failed to serialize config to TOML")?;
        fs::write(config_path, config_data)
            .with_context(|| format!("Failed to write config file at {:?}", config_path))?;
        Ok(())
    }

    pub fn set_option(&mut self, option: &str, value: &str) -> std::result::Result<(), String> {
        match option {
            "editor" => {
                if value.is_empty() {
                    return Err("editor cannot be empty".to_string());
                }
                self.editor = Some(value.to_string());
            }
            "language" => {
                if !matches!(
                    value,
                    "rust" | "python3" | "pythondata" | "mysql" | "postgresql" | "javascript"
                ) {
                    return Err(format!(
                        "unsupported language '{}'; expected rust, python3, pythondata, mysql, postgresql, or javascript",
                        value
                    ));
                }
                self.language = Some(value.to_string());
            }
            "show_description" | "show-description" => {
                self.show_description = Some(
                    value
                        .parse()
                        .map_err(|_| "show_description must be true or false".to_string())?,
                );
            }
            "solutions_dir" | "solutions-dir" => {
                if value.is_empty() {
                    return Err("solutions_dir cannot be empty".to_string());
                }
                self.solutions_dir = Some(PathBuf::from(value));
            }
            _ => {
                return Err(format!(
                    "unknown config option '{}'; expected one of: {}",
                    option,
                    CONFIG_OPTIONS.join(", ")
                ));
            }
        }
        Ok(())
    }
}

pub static CONFIG: OnceLock<Config> = OnceLock::new();

/// The configured `solutions_dir` with `~` expanded. Unset (or config not
/// loaded) gives an empty path, so joined file names stay bare and resolve in
/// the current directory as before.
pub fn solutions_dir() -> PathBuf {
    CONFIG
        .get()
        .and_then(|config| config.solutions_dir.as_deref())
        .map_or_else(PathBuf::new, expand_tilde)
}

/// Expands a leading `~` to the home directory; any other path is returned
/// unchanged.
fn expand_tilde(path: &Path) -> PathBuf {
    match path.strip_prefix("~") {
        Ok(rest) => directories::BaseDirs::new()
            .map(|dirs| dirs.home_dir().join(rest))
            .unwrap_or_else(|| path.to_path_buf()),
        Err(_) => path.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_tilde_uses_the_home_directory() {
        let home = directories::BaseDirs::new()
            .unwrap()
            .home_dir()
            .to_path_buf();
        assert_eq!(expand_tilde(Path::new("~")), home);
        assert_eq!(
            expand_tilde(Path::new("~/Documents/LeetCode")),
            home.join("Documents/LeetCode")
        );
    }

    #[test]
    fn expand_tilde_leaves_other_paths_alone() {
        assert_eq!(expand_tilde(Path::new("/tmp/lc")), PathBuf::from("/tmp/lc"));
        assert_eq!(
            expand_tilde(Path::new("solutions")),
            PathBuf::from("solutions")
        );
        assert_eq!(
            expand_tilde(Path::new("~user/lc")),
            PathBuf::from("~user/lc")
        );
    }

    #[test]
    fn solutions_dir_is_optional_in_toml() {
        let config: Config = toml::from_str("editor = \"nvim\"").unwrap();
        assert_eq!(config.solutions_dir, None);
        let config: Config = toml::from_str("solutions_dir = \"~/lc\"").unwrap();
        assert_eq!(config.solutions_dir, Some(PathBuf::from("~/lc")));
    }

    #[test]
    fn config_round_trips_through_a_file() {
        let path = std::env::temp_dir().join(format!("leetrs-config-{}.toml", std::process::id()));
        let config = Config::default();

        config.save_to_path(&path).unwrap();
        let loaded = Config::from_path(&path).unwrap();
        fs::remove_file(path).unwrap();

        assert_eq!(loaded.editor, config.editor);
        assert_eq!(loaded.language, config.language);
        assert_eq!(loaded.show_description, config.show_description);
        assert_eq!(loaded.solutions_dir, config.solutions_dir);
    }

    #[test]
    fn set_option_updates_and_validates_values() {
        let mut config = Config::default();
        config.set_option("editor", "code").unwrap();
        config.set_option("language", "rust").unwrap();
        config.set_option("show-description", "false").unwrap();
        config.set_option("solutions_dir", "~/leetcode").unwrap();

        assert_eq!(config.editor.as_deref(), Some("code"));
        assert_eq!(config.language.as_deref(), Some("rust"));
        assert_eq!(config.show_description, Some(false));
        assert_eq!(config.solutions_dir, Some(PathBuf::from("~/leetcode")));
        assert!(config.set_option("language", "go").is_err());
        assert!(config.set_option("show_description", "maybe").is_err());
        assert!(config.set_option("editor", "").is_err());
        assert!(config.set_option("solutions_dir", "").is_err());
        assert!(config.set_option("unknown", "value").is_err());
    }
}
