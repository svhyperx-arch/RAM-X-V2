use std::env;
use std::fs;
use std::path::PathBuf;

pub const VALID_THRESHOLDS: [u8; 4] = [75, 80, 85, 90];
pub const DEFAULT_THRESHOLD: u8 = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppConfig {
    pub auto_clean: bool,
    pub threshold: u8,
    pub dark_mode: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            auto_clean: false,
            threshold: DEFAULT_THRESHOLD,
            dark_mode: true,
        }
    }
}

impl AppConfig {
    pub fn load() -> Self {
        let path = config_path();
        match fs::read_to_string(&path) {
            Ok(content) => Self::parse_ini(&content),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        let path = config_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&path, self.to_ini());
    }

    pub fn to_ini(&self) -> String {
        let threshold = normalize_threshold(self.threshold);
        format!(
            "auto_clean={}\nthreshold={}\ndark_mode={}\n",
            self.auto_clean, threshold, self.dark_mode
        )
    }

    pub fn parse_ini(input: &str) -> Self {
        let mut cfg = Self::default();
        for raw_line in input.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();
            match key {
                "auto_clean" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.auto_clean = b;
                    }
                }
                "threshold" => {
                    if let Ok(n) = val.parse::<u8>() {
                        cfg.threshold = normalize_threshold(n);
                    }
                }
                "dark_mode" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.dark_mode = b;
                    }
                }
                _ => {}
            }
        }
        cfg
    }
}

pub fn normalize_threshold(val: u8) -> u8 {
    if VALID_THRESHOLDS.contains(&val) {
        val
    } else {
        DEFAULT_THRESHOLD
    }
}

fn parse_bool(s: &str) -> Option<bool> {
    if s.eq_ignore_ascii_case("true") || s == "1" {
        Some(true)
    } else if s.eq_ignore_ascii_case("false") || s == "0" {
        Some(false)
    } else {
        None
    }
}

pub fn config_path() -> PathBuf {
    if let Some(appdata) = env::var_os("APPDATA") {
        PathBuf::from(appdata).join("RAMX").join("ramx_config.ini")
    } else {
        PathBuf::from("ramx_config.ini")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_starts_in_dark_mode() {
        let def = AppConfig::default();
        assert!(def.dark_mode);
        assert!(!def.auto_clean);
        assert_eq!(def.threshold, DEFAULT_THRESHOLD);

        let missing_theme = AppConfig::parse_ini("auto_clean=true\nthreshold=90\n");
        assert!(missing_theme.dark_mode);

        let explicit_light = AppConfig::parse_ini("dark_mode=false\n");
        assert!(!explicit_light.dark_mode);
    }

    #[test]
    fn ini_roundtrip_preserves_settings() {
        let original = AppConfig {
            auto_clean: true,
            threshold: 85,
            dark_mode: true,
        };
        let parsed = AppConfig::parse_ini(&original.to_ini());
        assert_eq!(parsed, original);
    }

    #[test]
    fn ini_handles_invalid_and_comments() {
        let raw = "# RAM X V2 config\nauto_clean = true\nthreshold = 42\ndark_mode = 1\nunknown=abc\n";
        let parsed = AppConfig::parse_ini(raw);
        assert!(parsed.auto_clean);
        assert_eq!(parsed.threshold, DEFAULT_THRESHOLD);
        assert!(parsed.dark_mode);
    }
}
