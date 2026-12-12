use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecordMode {
    Toggle,
    PushToTalk,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub whisper_base_url: String,
    pub whisper_api_key: String,
    pub whisper_model: String,
    pub llm_enabled: bool,
    pub llm_base_url: String,
    pub llm_api_key: String,
    pub llm_model: String,
    pub proxy: String,
    pub hotkey: String,
    pub mode: RecordMode,
    pub auto_insert: bool,
    #[serde(default)]
    pub window_x: Option<f32>,
    #[serde(default)]
    pub window_y: Option<f32>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            whisper_base_url: "https://api.groq.com/openai/v1".to_string(),
            whisper_api_key: String::new(),
            whisper_model: "whisper-large-v3-turbo".to_string(),
            llm_enabled: true,
            llm_base_url: "https://api.groq.com/openai/v1".to_string(),
            llm_api_key: String::new(),
            llm_model: "llama-3.3-70b-versatile".to_string(),
            proxy: String::new(),
            hotkey: "Alt+V".to_string(),
            mode: RecordMode::Toggle,
            auto_insert: true,
            window_x: None,
            window_y: None,
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let path = Self::path();
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(config) = serde_json::from_str::<Config>(&text) {
                return config;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(Self::path(), text);
        }
    }

    pub fn path() -> PathBuf {
        if let Ok(mut path) = std::env::current_exe() {
            path.pop();
            path.push("config.json");
            path
        } else {
            PathBuf::from("config.json")
        }
    }
}
