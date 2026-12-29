use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProxyMode {
    #[default]
    Off,
    External,
    Builtin,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SshTunnelConfig {
    pub host: String,
    pub user: String,
    pub ssh_port: u16,
    pub identity_file: String,
    pub local_port: u16,
    pub auto_connect: bool,
    pub reconnect: bool,
    pub show_exit_ip: bool,
}

impl Default for SshTunnelConfig {
    fn default() -> Self {
        Self {
            host: String::new(),
            user: String::new(),
            ssh_port: 22,
            identity_file: String::new(),
            local_port: 0,
            auto_connect: true,
            reconnect: true,
            show_exit_ip: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AsrMode {
    #[serde(rename = "local_tinyasr")]
    LocalTinyAsr,
    #[serde(rename = "cloud_api")]
    CloudApi,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TinyAsrMode {
    #[default]
    #[serde(rename = "batch")]
    Batch,
    #[serde(rename = "stream")]
    Stream,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TinyAsrLang {
    #[default]
    #[serde(rename = "ru")]
    Ru,
    #[serde(rename = "en")]
    En,
    #[serde(rename = "auto")]
    Auto,
}

impl TinyAsrLang {
    pub fn code(self) -> Option<&'static str> {
        match self {
            Self::Ru => Some("ru"),
            Self::En => Some("en"),
            Self::Auto => None,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TinyAsrQuality {
    #[default]
    #[serde(rename = "fast")]
    Fast,
    #[serde(rename = "accurate")]
    Accurate,
}

impl TinyAsrQuality {
    pub fn beam(self) -> usize {
        match self {
            Self::Fast => 1,
            Self::Accurate => 2,
        }
    }
}

fn d_asr_mode() -> AsrMode {
    AsrMode::CloudApi
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecordMode {
    #[default]
    Toggle,
    PushToTalk,
}

fn d_url() -> String {
    "https://api.groq.com/openai/v1".to_string()
}
fn d_wm() -> String {
    "whisper-large-v3-turbo".to_string()
}
fn d_lm() -> String {
    "llama-3.3-70b-versatile".to_string()
}
fn d_hk() -> String {
    "Alt+V".to_string()
}
fn d_true() -> bool {
    true
}
fn d_theme() -> String {
    "horizon".to_string()
}
fn d_repo() -> String {
    "chupuka/CastHyast".to_string()
}
fn d_silence_ms() -> u32 {
    1200
}
fn d_llm_preset() -> String {
    "clean".to_string()
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PasteSuffix {
    #[default]
    #[serde(rename = "none")]
    None,
    #[serde(rename = "space")]
    Space,
    #[serde(rename = "enter")]
    Enter,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CloudLang {
    #[default]
    #[serde(rename = "ru")]
    Ru,
    #[serde(rename = "en")]
    En,
    #[serde(rename = "auto")]
    Auto,
}

impl CloudLang {
    pub fn api_code(self) -> Option<&'static str> {
        match self {
            Self::Ru => Some("ru"),
            Self::En => Some("en"),
            Self::Auto => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    #[serde(default = "d_url")]
    pub whisper_base_url: String,
    #[serde(default)]
    pub whisper_api_key: String,
    #[serde(default = "d_wm")]
    pub whisper_model: String,
    #[serde(default = "d_true")]
    pub llm_enabled: bool,
    #[serde(default = "d_url")]
    pub llm_base_url: String,
    #[serde(default)]
    pub llm_api_key: String,
    #[serde(default = "d_lm")]
    pub llm_model: String,
    #[serde(default)]
    pub proxy: String,
    #[serde(default)]
    pub proxy_mode: ProxyMode,
    #[serde(default)]
    pub ssh: SshTunnelConfig,
    #[serde(default = "d_repo")]
    pub github_repo: String,
    #[serde(default = "d_theme")]
    pub theme: String,
    #[serde(default = "d_hk")]
    pub hotkey: String,
    #[serde(default)]
    pub mode: RecordMode,
    #[serde(default = "d_asr_mode")]
    pub asr_mode: AsrMode,
    #[serde(default)]
    pub tinyasr_mode: TinyAsrMode,
    #[serde(default)]
    pub tinyasr_lang: TinyAsrLang,
    #[serde(default)]
    pub tinyasr_quality: TinyAsrQuality,
    #[serde(default)]
    pub tinyasr_auto_stop: bool,
    #[serde(default = "d_true")]
    pub auto_insert: bool,
    #[serde(default = "d_true")]
    pub close_to_tray: bool,
    #[serde(default)]
    pub mic_device: String,
    #[serde(default)]
    pub window_x: Option<f32>,
    #[serde(default)]
    pub window_y: Option<f32>,
    #[serde(default)]
    pub cloud_lang: CloudLang,
    #[serde(default = "d_true")]
    pub tinyasr_offline_only: bool,
    #[serde(default = "d_silence_ms")]
    pub auto_stop_silence_ms: u32,
    #[serde(default = "d_true")]
    pub smart_spacing: bool,
    #[serde(default)]
    pub voice_punctuation: bool,
    #[serde(default)]
    pub dictation_rules: String,
    #[serde(default = "d_llm_preset")]
    pub llm_preset: String,
    #[serde(default)]
    pub llm_custom_prompt: String,
    #[serde(default)]
    pub restore_clipboard: bool,
    #[serde(default)]
    pub paste_suffix: PasteSuffix,
    #[serde(default = "d_true")]
    pub eco_background: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            whisper_base_url: d_url(),
            whisper_api_key: String::new(),
            whisper_model: d_wm(),
            llm_enabled: true,
            llm_base_url: d_url(),
            llm_api_key: String::new(),
            llm_model: d_lm(),
            proxy: String::new(),
            proxy_mode: ProxyMode::Off,
            ssh: SshTunnelConfig::default(),
            github_repo: d_repo(),
            theme: d_theme(),
            hotkey: d_hk(),
            mode: RecordMode::Toggle,
            asr_mode: d_asr_mode(),
            tinyasr_mode: TinyAsrMode::Batch,
            tinyasr_lang: TinyAsrLang::Ru,
            tinyasr_quality: TinyAsrQuality::Fast,
            tinyasr_auto_stop: false,
            auto_insert: true,
            close_to_tray: true,
            mic_device: String::new(),
            window_x: None,
            window_y: None,
            cloud_lang: CloudLang::Ru,
            tinyasr_offline_only: true,
            auto_stop_silence_ms: 1200,
            smart_spacing: true,
            voice_punctuation: false,
            dictation_rules: String::new(),
            llm_preset: d_llm_preset(),
            llm_custom_prompt: String::new(),
            restore_clipboard: false,
            paste_suffix: PasteSuffix::None,
            eco_background: true,
        }
    }
}

impl AppConfig {
    pub fn load() -> Self {
        let path = Self::path();
        let legacy = Self::legacy_path();
        if !path.exists() && legacy != path && legacy.exists() {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::copy(&legacy, &path);
        }
        if let Some(config) = Self::read(&path) {
            return config;
        }
        if legacy != path {
            if let Some(config) = Self::read(&legacy) {
                return config;
            }
        }
        Self::default()
    }

    fn read(path: &PathBuf) -> Option<Self> {
        let text = std::fs::read_to_string(path).ok()?;
        let mut value: serde_json::Value = serde_json::from_str(&text).ok()?;
        let old_theme = value.get("theme").and_then(|item| item.as_str());
        if matches!(old_theme, Some("liquid" | "classic")) {
            value["theme"] = serde_json::Value::String("horizon".to_string());
        } else if matches!(old_theme, Some("nebula" | "pulse")) {
            value["theme"] = serde_json::Value::String("glow".to_string());
        } else if matches!(old_theme, Some("pixel")) {
            value["theme"] = serde_json::Value::String("arc".to_string());
        }
        if let Some(map) = value.as_object_mut() {
            if !map.contains_key("proxy_mode") {
                let has_proxy = map
                    .get("proxy")
                    .and_then(|item| item.as_str())
                    .map(|item| !item.trim().is_empty())
                    .unwrap_or(false);
                map.insert(
                    "proxy_mode".to_string(),
                    serde_json::Value::String(if has_proxy {
                        "external".to_string()
                    } else {
                        "off".to_string()
                    }),
                );
            }
        }
        serde_json::from_value(value).ok()
    }

    pub fn save(&self) {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let Ok(text) = serde_json::to_string_pretty(self) else {
            return;
        };
        let tmp = path.with_file_name("config.json.tmp");
        if std::fs::write(&tmp, &text).is_err() {
            return;
        }
        if std::fs::rename(&tmp, &path).is_err() {
            let _ = std::fs::remove_file(&path);
            let _ = std::fs::rename(&tmp, &path);
        }
    }

    pub fn path() -> PathBuf {
        if let Ok(appdata) = std::env::var("APPDATA") {
            if !appdata.trim().is_empty() {
                return PathBuf::from(appdata).join("CastHyast").join("config.json");
            }
        }
        Self::legacy_path()
    }

    fn legacy_path() -> PathBuf {
        Self::exe_dir().join("config.json")
    }

    fn exe_dir() -> PathBuf {
        std::env::current_exe()
            .map(|mut p| {
                p.pop();
                p
            })
            .unwrap_or_else(|_| PathBuf::from("."))
    }
}
