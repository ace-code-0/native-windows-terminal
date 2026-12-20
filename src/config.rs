use std::{path::PathBuf, sync::OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    PowerShell7,
    WindowsPowerShell,
    CommandPrompt,
}

impl Profile {
    pub fn executable(self) -> &'static str {
        match self {
            Self::PowerShell7 => "pwsh.exe",
            Self::WindowsPowerShell => "powershell.exe",
            Self::CommandPrompt => "cmd.exe",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::PowerShell7 => "PowerShell 7",
            Self::WindowsPowerShell => "Windows PowerShell",
            Self::CommandPrompt => "Command Prompt",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub profile: Profile,
    pub history_capacity: usize,
    pub font_family: String,
    pub font_size_tenths: i32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            profile: Profile::PowerShell7,
            history_capacity: 10_000,
            font_family: "Consolas".into(),
            font_size_tenths: 135,
        }
    }
}

impl Config {
    fn parse(text: &str) -> Self {
        let mut config = Self::default();

        for line in text.trim_start_matches('\u{feff}').lines() {
            let line = line.trim();

            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }

            let Some((key, value)) = line.split_once('=') else {
                continue;
            };

            let value = value.trim();

            match key.trim() {
                "profile" => {
                    config.profile = match value {
                        "powershell7" => Profile::PowerShell7,
                        "windows-powershell" => Profile::WindowsPowerShell,
                        "cmd" => Profile::CommandPrompt,
                        _ => config.profile,
                    };
                }
                "font_family" => {
                    if !value.is_empty()
                        && value.encode_utf16().count() <= 31
                        && !value.chars().any(char::is_control)
                    {
                        config.font_family = value.into();
                    }
                }
                "font_size" => {
                    if let Ok(size) = value.parse::<f64>() {
                        if size.is_finite() {
                            config.font_size_tenths = (size.clamp(6.0, 72.0) * 10.0).round() as i32;
                        }
                    }
                }
                "history_capacity" => {
                    if let Ok(capacity) = value.parse::<usize>() {
                        config.history_capacity = capacity.min(1_000_000);
                    }
                }
                _ => {}
            }
        }

        config
    }

    pub fn path() -> PathBuf {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("NWT")
            .join("config.ini")
    }

    fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .map(|text| Self::parse(&text))
            .unwrap_or_default()
    }
}

pub fn save_font(family: &str, size_tenths: i32) -> std::io::Result<()> {
    let path = Config::path();
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };

    let mut output = String::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        if line
            .split_once('=')
            .is_some_and(|(key, _)| matches!(key.trim(), "font_family" | "font_size"))
        {
            continue;
        }
        output.push_str(line);
        output.push('\n');
    }

    output.push_str(&format!(
        "font_family={family}\nfont_size={}.{}\n",
        size_tenths / 10,
        size_tenths % 10
    ));
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, output)
}

static CONFIG: OnceLock<Config> = OnceLock::new();

pub fn current() -> &'static Config {
    CONFIG.get_or_init(|| {
        if cfg!(test) {
            Config::default()
        } else {
            Config::load()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_configuration() {
        let config = Config::parse("");

        assert_eq!(config.profile, Profile::PowerShell7);
        assert_eq!(config.history_capacity, 10_000);
    }

    #[test]
    fn custom_configuration() {
        let config = Config::parse("profile=cmd\nhistory_capacity=25000");

        assert_eq!(config.profile, Profile::CommandPrompt);
        assert_eq!(config.profile.executable(), "cmd.exe");
        assert_eq!(config.history_capacity, 25_000);
    }

    #[test]
    fn invalid_configuration() {
        let config = Config::parse("profile=invalid\nhistory_capacity=-1");

        assert_eq!(config, Config::default());
    }

    #[test]
    fn history_limits() {
        assert_eq!(Config::parse("history_capacity=0").history_capacity, 0);

        assert_eq!(
            Config::parse("history_capacity=999999999").history_capacity,
            1_000_000,
        );
    }
}
