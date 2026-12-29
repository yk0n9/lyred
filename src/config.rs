use std::{
    fs, io,
    path::{Path, PathBuf},
};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::{input::VKey, maps::DEFAULT_MAP};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FunctionKeys {
    pub play: VKey,
    pub pause: VKey,
    pub stop: VKey,
}

impl Default for FunctionKeys {
    fn default() -> Self {
        Self {
            play: VKey::Space,
            pause: VKey::BackSpace,
            stop: VKey::Control,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    GenShin,
    VRChat,
    DeltaForce,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayMode {
    #[default]
    Once,
    OneLoop,
    Loop,
    Random,
}

impl PlayMode {
    pub fn uses_library(self) -> bool {
        matches!(self, Self::Loop | Self::Random)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub midi_dir: PathBuf,
    pub function_key: FunctionKeys,
    pub map: [VKey; 21],
    pub mode: Mode,
    pub play_mode: PlayMode,
    pub speed: f64,
    pub global_shortcuts: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            midi_dir: PathBuf::new(),
            function_key: FunctionKeys::default(),
            map: DEFAULT_MAP,
            mode: Mode::default(),
            play_mode: PlayMode::default(),
            speed: 1.0,
            global_shortcuts: true,
        }
    }
}

pub fn config_path() -> PathBuf {
    ProjectDirs::from("com", "yk0n9", "Lyred")
        .map(|dirs| dirs.config_dir().join("config.ron"))
        .unwrap_or_else(|| PathBuf::from("config.ron"))
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, String> {
        let data = match fs::read_to_string(path) {
            Ok(data) => data,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                match fs::read_to_string("config.ron") {
                    Ok(data) => data,
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {
                        return Ok(Self::default())
                    }
                    Err(error) => return Err(format!("无法读取旧设置：{error}")),
                }
            }
            Err(error) => return Err(format!("无法读取设置：{error}")),
        };
        let mut config: Self =
            ron::from_str(&data).map_err(|error| format!("设置格式错误：{error}"))?;
        config.speed = if config.speed.is_finite() {
            config.speed.clamp(0.1, 5.0)
        } else {
            1.0
        };
        Ok(config)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let data = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|error| error.to_string())?;
        let parent = path
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        use std::io::Write;
        let mut file =
            tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
        file.write_all(data.as_bytes())
            .map_err(|error| error.to_string())?;
        file.persist(path).map_err(|error| error.to_string())?;
        Ok(())
    }
}
