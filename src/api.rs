use crate::config::Config;
use std::time::Duration;
use tokio::sync::mpsc;

pub enum WorkerEvent {
    Stage(String),
    Done(String),
    Failed(String),
}

const SYSTEM_PROMPT: &str = "Отредактируй голосовой ввод на русском языке: расставь знаки препинания и убери слова-паразиты, но строго сохраняй оригинальный стиль речи, сленг, мат и IT-англицизмы (не переводи их и не искажай). Верни только итоговый текст без пояснений";

pub async fn run(config: Config, wav: Vec<u8>, events: mpsc::Sender<WorkerEvent>) {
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

fn build_client(config: &Config) -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder().timeout(Duration::from_secs(120));
    let proxy = config.proxy.trim();
    if !proxy.is_empty() {
        let proxy = reqwest::Proxy::all(proxy.to_string())
            .map_err(|e| format!("Некорректный прокси: {e}"))?;
        builder = builder.proxy(proxy);
    }
    builder
        .build()
        .map_err(|e| format!("Не удалось создать HTTP-клиент: {e}"))
}

async fn transcribe(
    client: &reqwest::Client,
    config: &Config,
    wav: Vec<u8>,
) -> Result<String, String> {
    let url = endpoint(&config.whisper_base_url, "audio/transcriptions");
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
        .post(url)
        .bearer_auth(config.whisper_api_key.trim())
        .multipart(form)
        .send()
        .await
        .map_err(|e| format!("Запрос Whisper не выполнен: {e}"))?;
    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("Whisper вернул ошибку {status}: {}", short(&body)));
    }
    let value: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("Некорректный ответ Whisper: {e}"))?;
    Ok(value
        .get("text")
        .and_then(|text| text.as_str())
        .unwrap_or_default()
        .trim()
        .to_string())
}

async fn refine(client: &reqwest::Client, config: &Config, text: &str) -> Result<String, String> {
    let url = endpoint(&config.llm_base_url, "chat/completions");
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
        .post(url)
        .bearer_auth(key)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Запрос редактора не выполнен: {e}"))?;
    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("Редактор вернул ошибку {status}: {}", short(&body)));
    }
    let value: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("Некорректный ответ редактора: {e}"))?;
    let content = value
        .get("choices")
        .and_then(|choices| choices.get(0))
        .and_then(|choice| choice.get("message"))
        .and_then(|message| message.get("content"))
        .and_then(|content| content.as_str())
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
    format!("{}/{}", base.trim().trim_end_matches('/'), path)
}

fn short(text: &str) -> String {
    text.chars().take(300).collect()
}
