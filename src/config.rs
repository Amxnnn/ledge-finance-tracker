use std::fs;
use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use directories::ProjectDirs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub currency: String,
    pub tags: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            currency: "$".to_string(),
            tags: vec![
                "food".to_string(),
                "travel".to_string(),
                "shopping".to_string(),
                "bills".to_string(),
                "salary".to_string(),
                "other".to_string(),
            ],
        }
    }
}

fn config_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        // AppData\Roaming\ayan\ledge\config\config.yaml
        if let Some(proj_dirs) = ProjectDirs::from("", "ayan", "ledge") {
            let mut path = proj_dirs.config_dir().to_path_buf();
            path.push("config.yaml");
            return Some(path);
        }
    }
    #[cfg(target_os = "macos")]
    {
        // ~/Library/Preferences/com.ayan.ledge/config.yaml
        if let Some(proj_dirs) = ProjectDirs::from("com", "ayan", "ledge") {
            let mut path = proj_dirs.preference_dir().to_path_buf();
            path.push("config.yaml");
            return Some(path);
        }
    }
    #[cfg(target_os = "linux")]
    {
        // ~/.config/ledge/config.yaml
        if let Some(proj_dirs) = ProjectDirs::from("", "", "ledge") {
            let mut path = proj_dirs.config_dir().to_path_buf();
            path.push("config.yaml");
            return Some(path);
        }
    }
    #[allow(unreachable_code)]
    None
}

pub fn load_or_create() -> Result<Config, Box<dyn std::error::Error>> {
    let path = config_path().ok_or("Could not determine config directory")?;

    if path.exists() {
        let contents = fs::read_to_string(&path)?;
        // Fall back to defaults if YAML is malformed rather than crashing
        let config: Config = serde_yaml::from_str(&contents).unwrap_or_default();
        return Ok(config);
    }

    // Create parent directories if needed
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let default_config = Config::default();
    let yaml = serde_yaml::to_string(&default_config)?;
    fs::write(&path, yaml)?;

    Ok(default_config)
}
