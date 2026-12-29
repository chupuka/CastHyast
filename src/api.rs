use crate::config::{AppConfig, ProxyMode};
use std::time::Duration;
use tokio::sync::mpsc;

pub enum WorkerEvent {
    Stage(String),
    Partial(String),
    Done(String),
    Failed(String),
}

const SYSTEM_PROMPT: &str = "Отредактируй голосовой ввод на русском языке: расставь знаки препинания и убери слова-паразиты, но строго сохраняй оригинальный стиль речи, сленг, мат и IT-англицизмы (не переводи их и не искажай). Верни только итоговый текст без пояснений";

const REQUEST_TIMEOUT_SECS: u64 = 120;
const CONNECT_TIMEOUT_SECS: u64 = 10;

static CLIENT_CACHE: std::sync::OnceLock<std::sync::Mutex<Option<(String, reqwest::Client)>>> =
    std::sync::OnceLock::new();

fn cached_client(key: &str) -> Option<reqwest::Client> {
    let slot = CLIENT_CACHE.get_or_init(|| std::sync::Mutex::new(None));
    let guard = slot.lock().ok()?;
    match &*guard {
        Some((stored, client)) if stored == key => Some(client.clone()),
        _ => None,
    }
}

fn store_client(key: String, client: reqwest::Client) {
    let slot = CLIENT_CACHE.get_or_init(|| std::sync::Mutex::new(None));
    if let Ok(mut guard) = slot.lock() {
        *guard = Some((key, client));
    }
}

pub async fn run(config: AppConfig, wav: Vec<u8>, events: mpsc::Sender<WorkerEvent>) {
    let (client, used_proxy) = match build_client(&config) {
        Ok(client) => {
            let used = matches!(effective_proxy(&config), Ok(Some(_)));
            (client, used)
        }
        Err(error) => {
            let tunnel_down = config.proxy_mode == ProxyMode::Builtin
                && !crate::net::global_tunnel().tunnel_ready();
            if !tunnel_down {
                let _ = events.send(WorkerEvent::Failed(error)).await;
                return;
            }
            let _ = events
                .send(WorkerEvent::Stage(
                    "SSH-прокси недоступен, отправляю напрямую...".to_string(),
                ))
                .await;
            match build_client_direct(&config) {
                Ok(client) => (client, false),
                Err(_) => {
                    let _ = events.send(WorkerEvent::Failed(error)).await;
                    return;
                }
            }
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
        .send(WorkerEvent::Stage("Отправляю...".to_string()))
        .await;
    let first = transcribe(&client, &config, wav.clone(), &events).await;
    let transcript = match first {
        Ok(text) => Ok(text),
        Err(error) if used_proxy => match build_client_direct(&config) {
            Ok(direct) => match transcribe(&direct, &config, wav, &events).await {
                Ok(text) => Ok(text),
                Err(_) => Err(error),
            },
            Err(_) => Err(error),
        },
        Err(error) => Err(error),
    };
    match transcript {
        Ok(raw) => {
            if raw.trim().is_empty() {
                let _ = events
                    .send(WorkerEvent::Failed("API не вернул текст".to_string()))
                    .await;
            } else if config.llm_enabled {
                let _ = events
                    .send(WorkerEvent::Stage("Редактирую...".to_string()))
                    .await;
                let finished = refine_text(&config, &raw)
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
    build_client_inner(config, true)
}

fn build_client_direct(config: &AppConfig) -> Result<reqwest::Client, String> {
    build_client_inner(config, false)
}

fn build_client_inner(config: &AppConfig, use_proxy: bool) -> Result<reqwest::Client, String> {
    let proxy = if use_proxy {
        effective_proxy(config)?
    } else {
        None
    };
    let key = match &proxy {
        Some(value) => format!("proxy:{value}"),
        None => "direct".to_string(),
    };
    if let Some(client) = cached_client(&key) {
        return Ok(client);
    }
    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
        .connect_timeout(Duration::from_secs(CONNECT_TIMEOUT_SECS))
        .tcp_nodelay(true)
        .user_agent("CastHyast");
    if let Some(value) = &proxy {
        builder = builder.proxy(
            reqwest::Proxy::all(value.clone())
                .map_err(|e| format!("Некорректный прокси: {}", error_chain(&e)))?,
        );
    }
    let client = builder
        .build()
        .map_err(|e| format!("Не удалось создать HTTP-клиент: {}", error_chain(&e)))?;
    store_client(key, client.clone());
    Ok(client)
}

pub(crate) fn build_download_client(
    config: &AppConfig,
    use_proxy: bool,
) -> Result<reqwest::Client, String> {
    let proxy = if use_proxy {
        effective_proxy(config).ok().flatten()
    } else {
        None
    };
    let mut builder = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(CONNECT_TIMEOUT_SECS))
        .tcp_nodelay(true)
        .user_agent("CastHyast");
    if let Some(value) = &proxy {
        builder = builder.proxy(
            reqwest::Proxy::all(value.clone())
                .map_err(|e| format!("Некорректный прокси: {}", error_chain(&e)))?,
        );
    }
    builder
        .build()
        .map_err(|e| format!("Не удалось создать HTTP-клиент: {}", error_chain(&e)))
}

pub async fn fetch_exit_ip(config: &AppConfig) -> Result<String, String> {
    let client = build_client(config)?;
    let response = client
        .get("https://api.ipify.org")
        .send()
        .await
        .map_err(|e| format!("Не удалось выполнить проверку: {}", error_chain(&e)))?;
    if !response.status().is_success() {
        return Err(format!("Сервер проверки вернул {}", response.status()));
    }
    let text = response
        .text()
        .await
        .map_err(|e| format!("Не удалось прочитать ответ проверки: {}", error_chain(&e)))?;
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
    events: &mpsc::Sender<WorkerEvent>,
) -> Result<String, String> {
    let part = reqwest::multipart::Part::bytes(wav)
        .file_name("audio.wav")
        .mime_str("audio/wav")
        .map_err(|e| format!("Не удалось подготовить аудио: {}", error_chain(&e)))?;
    let mut form = reqwest::multipart::Form::new()
        .part("file", part)
        .text("model", config.whisper_model.clone())
        .text("response_format", "json");
    if let Some(code) = config.cloud_lang.api_code() {
        form = form.text("language", code);
    }
    let _ = events
        .send(WorkerEvent::Stage("Распознаю...".to_string()))
        .await;
    let response = client
        .post(endpoint(&config.whisper_base_url, "audio/transcriptions"))
        .bearer_auth(config.whisper_api_key.trim())
        .multipart(form)
        .send()
        .await
        .map_err(|e| format!("Запрос Whisper не выполнен: {}", error_chain(&e)))?;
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
        .map_err(|e| format!("Некорректный ответ Whisper: {}", error_chain(&e)))?;
    Ok(value
        .get("text")
        .and_then(|t| t.as_str())
        .unwrap_or_default()
        .trim()
        .to_string())
}

pub(crate) async fn refine_text(config: &AppConfig, text: &str) -> Result<String, String> {
    let client = build_client(config).or_else(|_| build_client_direct(config))?;
    let key = if config.llm_api_key.trim().is_empty() {
        config.whisper_api_key.trim()
    } else {
        config.llm_api_key.trim()
    };
    if key.is_empty() {
        return Err("Не задан API-ключ LLM".to_string());
    }
    let body = serde_json::json!({
        "model": config.llm_model,
        "messages": [
            {"role": "system", "content": system_prompt_for(config, text)},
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
        .map_err(|e| format!("Запрос редактора не выполнен: {}", error_chain(&e)))?;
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
        .map_err(|e| format!("Некорректный ответ редактора: {}", error_chain(&e)))?;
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

fn cyrillic_dominant(text: &str) -> bool {
    let mut cyrillic = 0usize;
    let mut letters = 0usize;
    for ch in text.chars() {
        if ch.is_alphabetic() {
            letters += 1;
            if matches!(ch, '\u{0400}'..='\u{04FF}') {
                cyrillic += 1;
            }
        }
    }
    letters == 0 || cyrillic * 2 >= letters
}

fn system_prompt_for(config: &AppConfig, text: &str) -> String {
    let ru = cyrillic_dominant(text);
    let custom = config.llm_custom_prompt.trim();
    if !custom.is_empty() {
        if ru {
            return format!("{custom}\nВерни только итоговый текст без пояснений. Сохраняй язык исходного текста.");
        }
        return format!("{custom}\nReturn only the final text without explanations. Keep the exact language of the input.");
    }
    match config.llm_preset.as_str() {
        "punct" => {
            if ru {
                "Расставь знаки препинания и исправь очевидные опечатки транскрибации на русском языке, но не меняй слова, стиль и порядок фраз. Верни только итоговый текст без пояснений".to_string()
            } else {
                "Add punctuation and capitalization to this English dictated text without changing any words or phrasing. Return only the final text without explanations".to_string()
            }
        }
        "business" => {
            if ru {
                "Отредактируй голосовой ввод на русском языке: убери слова-паразиты, расставь знаки препинания и сделай формулировки чёткими и деловыми, сохранив смысл и IT-термины. Верни только итоговый текст без пояснений".to_string()
            } else {
                "Edit this dictated English text: remove filler words, add punctuation, and make phrasing crisp and professional while preserving meaning and technical terms. Return only the final text without explanations".to_string()
            }
        }
        "list" => {
            if ru {
                "Отредактируй голосовой ввод: расставь знаки препинания и убери слова-паразиты. Если в речи перечисляются пункты, шаги или задачи — оформи их маркированным списком, иначе оставь связным текстом. Сохраняй язык и термины исходника. Верни только итоговый текст без пояснений".to_string()
            } else {
                "Edit this dictated text: add punctuation and remove filler words. If the speech lists items, steps, or tasks, format them as a clean bullet list; otherwise keep a coherent paragraph. Preserve the input language and terms. Return only the final text without explanations".to_string()
            }
        }
        _ => {
            if ru {
                SYSTEM_PROMPT.to_string()
            } else {
                "Edit the dictated text in English: add punctuation and capitalization and remove filler words, but strictly preserve the original wording, tone, slang, and technical terms. Return only the final text without explanations".to_string()
            }
        }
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

pub(crate) fn error_chain<E: std::error::Error>(error: &E) -> String {
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        message.push_str(": ");
        message.push_str(&cause.to_string());
        source = cause.source();
    }
    message.chars().take(1_200).collect()
}

fn short(text: &str) -> String {
    text.chars().take(300).collect()
}
