use crate::config::{AppConfig, ProxyMode};
use std::time::Duration;
use tokio::sync::mpsc;

pub enum WorkerEvent {
    Stage(String),
    Done(String),
    Failed(String),
}

const SYSTEM_PROMPT: &str = "Отредактируй голосовой ввод на русском языке: расставь знаки препинания и убери слова-паразиты, но строго сохраняй оригинальный стиль речи, сленг, мат и IT-англицизмы (не переводи их и не искажай). Верни только итоговый текст без пояснений";

pub async fn run(config: AppConfig, wav: Vec<u8>, events: mpsc::Sender<WorkerEvent>) {
    let client = match build_client(&config) {
        Ok(client) => client,
        Err(error) => {
            let _ = events.send(WorkerEvent::Failed(error)).await;
            return;
        }
    };
    if config.whisper_api_key.trim().is_empty() {
        let _ = events
            .send(WorkerEvent::Failed(
                "Не задан API-ключ Whisper в настройках".to_string(),
            ))
            .await;
        return;
    }
    let _ = events
        .send(WorkerEvent::Stage("Распознаю...".to_string()))
        .await;
    match transcribe(&client, &config, wav).await {
        Ok(raw) => {
            if raw.trim().is_empty() {
                let _ = events
                    .send(WorkerEvent::Failed("API не вернул текст".to_string()))
                    .await;
            } else if config.llm_enabled {
                let _ = events
                    .send(WorkerEvent::Stage("Редактирую...".to_string()))
                    .await;
                let finished = refine(&client, &config, &raw)
                    .await
                    .unwrap_or_else(|_| raw.clone());
                let _ = events.send(WorkerEvent::Done(finished)).await;
            } else {
                let _ = events.send(WorkerEvent::Done(raw)).await;
            }
        }
        Err(error) => {
            let _ = events.send(WorkerEvent::Failed(error)).await;
        }
    }
}

fn normalize_proxy(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("socks5://") {
        return format!("socks5h://{}", &trimmed["socks5://".len()..]);
    }
    if lower.starts_with("socks5h://") || trimmed.contains("://") {
        return trimmed.to_string();
    }
    format!("socks5h://{trimmed}")
}

fn effective_proxy(config: &AppConfig) -> Result<Option<String>, String> {
    match config.proxy_mode {
        ProxyMode::Off => Ok(None),
        ProxyMode::External => {
            let proxy = normalize_proxy(&config.proxy);
            Ok(if proxy.is_empty() { None } else { Some(proxy) })
        }
        ProxyMode::Builtin => match crate::net::global_tunnel().connected_port() {
            Some(port) => Ok(Some(format!("socks5h://127.0.0.1:{port}"))),
            None => Err("SSH-туннель не подключён".to_string()),
        },
    }
}

pub(crate) fn build_client(config: &AppConfig) -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(120))
        .connect_timeout(Duration::from_secs(10))
        .user_agent("CastHyast");
    if let Some(proxy) = effective_proxy(config)? {
        builder = builder
            .proxy(reqwest::Proxy::all(proxy).map_err(|e| format!("Некорректный прокси: {e}"))?);
    }
    builder
        .build()
        .map_err(|e| format!("Не удалось создать HTTP-клиент: {e}"))
}

pub async fn fetch_exit_ip(config: &AppConfig) -> Result<String, String> {
    let client = build_client(config)?;
    let response = client
        .get("https://api.ipify.org")
        .send()
        .await
        .map_err(|e| format!("Не удалось выполнить проверку: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("Сервер проверки вернул {}", response.status()));
    }
    let text = response
        .text()
        .await
        .map_err(|e| format!("Не удалось прочитать ответ проверки: {e}"))?;
    let ip = text.trim();
    if ip.is_empty() || ip.len() > 64 {
        return Err("Некорректный ответ сервера проверки".to_string());
    }
    Ok(ip.to_string())
}

async fn transcribe(
    client: &reqwest::Client,
    config: &AppConfig,
    wav: Vec<u8>,
) -> Result<String, String> {
    let part = reqwest::multipart::Part::bytes(wav)
        .file_name("audio.wav")
        .mime_str("audio/wav")
        .map_err(|e| format!("Не удалось подготовить аудио: {e}"))?;
    let form = reqwest::multipart::Form::new()
        .part("file", part)
        .text("model", config.whisper_model.clone())
        .text("language", "ru")
        .text("response_format", "json");
    let response = client
        .post(endpoint(&config.whisper_base_url, "audio/transcriptions"))
        .bearer_auth(config.whisper_api_key.trim())
        .multipart(form)
        .send()
        .await
        .map_err(|e| format!("Запрос Whisper не выполнен: {e}"))?;
    if !response.status().is_success() {
        let status = response.status();
        return Err(format!(
            "Whisper вернул ошибку {status}: {}",
            short(&response.text().await.unwrap_or_default())
        ));
    }
    let value: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("Некорректный ответ Whisper: {e}"))?;
    Ok(value
        .get("text")
        .and_then(|t| t.as_str())
        .unwrap_or_default()
        .trim()
        .to_string())
}

async fn refine(
    client: &reqwest::Client,
    config: &AppConfig,
    text: &str,
) -> Result<String, String> {
    let key = if config.llm_api_key.trim().is_empty() {
        config.whisper_api_key.trim()
    } else {
        config.llm_api_key.trim()
    };
    let body = serde_json::json!({
        "model": config.llm_model,
        "messages": [
            {"role": "system", "content": SYSTEM_PROMPT},
            {"role": "user", "content": text}
        ],
        "temperature": 0.3
    });
    let response = client
        .post(endpoint(&config.llm_base_url, "chat/completions"))
        .bearer_auth(key)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Запрос редактора не выполнен: {e}"))?;
    if !response.status().is_success() {
        let status = response.status();
        return Err(format!(
            "Редактор вернул ошибку {status}: {}",
            short(&response.text().await.unwrap_or_default())
        ));
    }
    let value: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("Некорректный ответ редактора: {e}"))?;
    let content = value
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|c| c.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();
    if content.is_empty() {
        Err("Редактор вернул пустой текст".to_string())
    } else {
        Ok(content)
    }
}

fn endpoint(base: &str, path: &str) -> String {
    let mut base = base.trim().trim_end_matches('/').to_string();
    if base.is_empty() {
        base = "https://api.groq.com/openai/v1".to_string();
    }
    let suffix = format!("/{path}");
    if base.ends_with(&suffix) {
        return base;
    }
    if base == "https://api.groq.com" {
        base = format!("{base}/openai/v1");
    } else if !base.ends_with("/v1") {
        base = format!("{base}/v1");
    }
    format!("{base}{suffix}")
}

fn short(text: &str) -> String {
    text.chars().take(300).collect()
}
