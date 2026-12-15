use crate::api::build_client;
use crate::config::AppConfig;
use crate::ui::CastApp;
use std::path::PathBuf;
use std::time::Instant;

pub(crate) enum UpdateEvent {
    CheckDone(Result<Option<(String, String)>, String>),
    DownloadDone(Result<String, String>),
    DownloadProgress(f32),
}

impl CastApp {
    pub(crate) fn show_update_badge(&mut self, kind: u8, text: String) {
        self.update_badge_kind = kind;
        self.update_badge_text = text;
        self.update_badge_at = Some(Instant::now());
    }

    pub(crate) fn clear_update_badge(&mut self) {
        self.update_badge_kind = 0;
        self.update_badge_text.clear();
        self.update_badge_at = None;
    }

    pub(crate) fn spawn_update_check(&mut self) {
        if self.update_checking {
            return;
        }
        if self.config.github_repo.trim().is_empty() {
            self.show_update_badge(3, "Задайте репозиторий GitHub".to_string());
            return;
        }
        self.update_checking = true;
        self.clear_update_badge();
        let (sender, receiver) = tokio::sync::mpsc::channel(8);
        self.update_rx = Some(receiver);
        let config = self.config.clone();
        self.runtime.spawn(async move {
            let result = fetch_latest_release(&config).await;
            let _ = sender.send(UpdateEvent::CheckDone(result)).await;
        });
    }

    pub(crate) fn start_download(&mut self) {
        if self.update_downloading {
            return;
        }
        let Some(url) = self.update_url.clone() else {
            return;
        };
        self.update_downloading = true;
        self.update_progress = 0.0;
        self.clear_update_badge();
        let (sender, receiver) = tokio::sync::mpsc::channel(8);
        self.update_rx = Some(receiver);
        let config = self.config.clone();
        let (progress_tx, mut progress_rx) = tokio::sync::mpsc::channel(16);
        let progress_sender = sender.clone();
        self.runtime.spawn(async move {
            while let Some(progress) = progress_rx.recv().await {
                if progress_sender
                    .send(UpdateEvent::DownloadProgress(progress))
                    .await
                    .is_err()
                {
                    break;
                }
            }
        });
        self.runtime.spawn(async move {
            let mapped = download_release(&config, &url, &progress_tx)
                .await
                .map(|path| path.display().to_string());
            let _ = sender.send(UpdateEvent::DownloadDone(mapped)).await;
        });
    }

    pub(crate) fn poll_updates(&mut self, context: &egui::Context) {
        let Some(mut receiver) = self.update_rx.take() else {
            return;
        };
        while let Ok(event) = receiver.try_recv() {
            match event {
                UpdateEvent::CheckDone(Ok(Some((version, url)))) => {
                    self.update_checking = false;
                    self.update_version = Some(version.clone());
                    self.update_url = Some(url);
                    self.clear_update_badge();
                }
                UpdateEvent::CheckDone(Ok(None)) => {
                    self.update_checking = false;
                    self.show_update_badge(1, "Актуально".to_string());
                }
                UpdateEvent::CheckDone(Err(error)) => {
                    self.update_checking = false;
                    let kind = update_error_kind(&error);
                    self.show_update_badge(kind, error);
                }
                UpdateEvent::DownloadProgress(progress) => {
                    self.update_progress = progress.clamp(0.0, 1.0);
                }
                UpdateEvent::DownloadDone(Ok(path)) => {
                    self.update_downloading = false;
                    self.update_progress = 0.0;
                    self.install_update(&path, context);
                }
                UpdateEvent::DownloadDone(Err(error)) => {
                    self.update_downloading = false;
                    let kind = update_error_kind(&error);
                    self.show_update_badge(kind, format!("Ошибка загрузки: {error}"));
                }
            }
        }
        self.update_rx = Some(receiver);
    }

    pub(crate) fn install_update(&mut self, downloaded: &str, context: &egui::Context) {
        self.config.save();
        let Ok(current) = std::env::current_exe() else {
            self.show_update_badge(3, "Не удалось найти исполняемый файл".to_string());
            return;
        };
        let old_path = std::path::PathBuf::from(format!("{}.old", current.display()));
        let _ = std::fs::remove_file(&old_path);
        if let Err(error) = std::fs::rename(&current, &old_path) {
            self.show_update_badge(2, format!("Не удалось заменить файл: {error}"));
            return;
        }
        if let Err(error) = std::fs::copy(downloaded, &current) {
            let _ = std::fs::rename(&old_path, &current);
            self.show_update_badge(2, format!("Не удалось установить обновление: {error}"));
            return;
        }
        let _ = std::fs::remove_file(downloaded);
        match std::process::Command::new(&current).spawn() {
            Ok(_) => {
                context.send_viewport_cmd(egui::ViewportCommand::Close);
                crate::net::global_tunnel().shutdown();
                std::process::exit(0);
            }
            Err(error) => {
                self.show_update_badge(2, format!("Не удалось запустить обновление: {error}"));
            }
        }
    }
}

pub(crate) fn update_error_kind(error: &str) -> u8 {
    let lowered = error.to_lowercase();
    if lowered.contains("404")
        || lowered.contains("не найден")
        || lowered.contains("нет файла")
        || lowered.contains("репозитор")
        || lowered.contains("not found")
    {
        3
    } else {
        2
    }
}

pub fn is_newer_version(remote: &str, current: &str) -> bool {
    let (remote_parts, remote_len) = parse_version(remote);
    let (current_parts, current_len) = parse_version(current);
    for index in 0..remote_len.max(current_len) {
        let remote_value = if index < remote_len {
            remote_parts[index]
        } else {
            0
        };
        let current_value = if index < current_len {
            current_parts[index]
        } else {
            0
        };
        if remote_value != current_value {
            return remote_value > current_value;
        }
    }
    false
}

fn parse_version(version: &str) -> ([u64; 8], usize) {
    let mut parts = [0u64; 8];
    let mut count = 0usize;
    for part in version
        .trim()
        .trim_start_matches('v')
        .split(['.', '-', '_'])
    {
        if count < 8 {
            parts[count] = part.parse::<u64>().unwrap_or(0);
            count += 1;
        }
    }
    (parts, count)
}

pub async fn fetch_latest_release(config: &AppConfig) -> Result<Option<(String, String)>, String> {
    let repo = config.github_repo.trim();
    if repo.is_empty() {
        return Ok(None);
    }
    let client = build_client(config)?;
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let response = client
        .get(&url)
        .header("User-Agent", "CastHyast")
        .send()
        .await
        .map_err(|e| format!("Запрос релиза не выполнен: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("GitHub вернул ошибку {}", response.status()));
    }
    let value: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("Некорректный ответ GitHub: {e}"))?;
    let tag = value
        .get("tag_name")
        .and_then(|i| i.as_str())
        .unwrap_or_default()
        .trim()
        .trim_start_matches('v')
        .to_string();
    if tag.is_empty() || !is_newer_version(&tag, env!("CARGO_PKG_VERSION")) {
        return Ok(None);
    }
    let mut exe_url = None;
    if let Some(assets) = value.get("assets").and_then(|i| i.as_array()) {
        for asset in assets {
            let name = asset
                .get("name")
                .and_then(|i| i.as_str())
                .unwrap_or_default();
            if name.to_ascii_lowercase().ends_with(".exe") {
                exe_url = asset
                    .get("browser_download_url")
                    .and_then(|i| i.as_str())
                    .map(|i| i.to_string());
                break;
            }
        }
    }
    match exe_url {
        Some(download_url) => Ok(Some((tag, download_url))),
        None => Err("В релизе нет файла .exe".to_string()),
    }
}

pub async fn download_release(
    config: &AppConfig,
    url: &str,
    progress: &tokio::sync::mpsc::Sender<f32>,
) -> Result<PathBuf, String> {
    let client = build_client(config)?;
    let mut response = client
        .get(url)
        .header("User-Agent", "CastHyast")
        .send()
        .await
        .map_err(|e| format!("Загрузка обновления не выполнена: {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "Сервер вернул ошибку {} при загрузке",
            response.status()
        ));
    }
    let total = response.content_length().unwrap_or(0);
    let mut bytes: Vec<u8> = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("Не удалось скачать обновление: {e}"))?
    {
        bytes.extend_from_slice(&chunk);
        if total > 0 {
            let _ = progress.try_send(bytes.len() as f32 / total as f32);
        }
    }
    let _ = progress.try_send(1.0);
    let target = std::env::temp_dir().join("cast-hyast-update.exe");
    let write_target = target.clone();
    tokio::task::spawn_blocking(move || std::fs::write(&write_target, &bytes))
        .await
        .map_err(|e| format!("Не удалось сохранить обновление: {e}"))?
        .map_err(|e| format!("Не удалось сохранить обновление: {e}"))?;
    Ok(target)
}
